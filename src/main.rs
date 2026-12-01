//! CLI entrypoint for `agy-bridge`.

use std::sync::Arc;

use clap::{Parser, Subcommand};
use tokio::sync::Notify;
use tracing_subscriber::EnvFilter;

use agy_bridge::antigravity::{detect_status, launch_with_proxy};
use agy_bridge::config::ConfigStore;
use agy_bridge::{AppState, serve, tray};

#[derive(Debug, Parser)]
#[command(name = "agy-bridge", version, about = "Local Gemini-wire proxy bridge and web control plane for Antigravity Desktop")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the local proxy server (with system tray by default)
    Serve {
        /// Open the embedded Web UI in the default browser on startup
        #[arg(long)]
        open: bool,
        /// Disable the system tray icon (headless mode)
        #[arg(long)]
        no_tray: bool,
        /// Launch Antigravity Desktop automatically once the proxy is ready
        #[arg(long)]
        launch: bool,
    },
    /// Launch Antigravity Desktop with environment variables routed through the local bridge
    Launch,
    /// Print detected Antigravity installation and config path
    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_target(false)
        .init();

    let cli = Cli::parse();
    let store = ConfigStore::open_default()?;

    match cli.command.unwrap_or(Commands::Serve {
        open: true,
        no_tray: false,
        launch: false,
    }) {
        Commands::Status => {
            let cfg = store.load()?;
            let proxy_url = format!("http://{}:{}", cfg.server.host, cfg.server.port);
            let status = detect_status(cfg.antigravity_resources.as_deref(), &proxy_url);
            println!("{}", serde_json::to_string_pretty(&status)?);
            println!("Config: {}", store.config_path().display());
            Ok(())
        }
        Commands::Launch => {
            let cfg = store.load()?;
            let proxy_url = format!("http://{}:{}", cfg.server.host, cfg.server.port);
            let exe = launch_with_proxy(cfg.antigravity_resources.as_deref(), &proxy_url)?;
            println!("Launched {exe} -> {proxy_url}");
            Ok(())
        }
        Commands::Serve {
            open: open_browser,
            no_tray,
            launch,
        } => {
            let state = Arc::new(AppState::new(store, true)?);
            let shutdown = Arc::new(Notify::new());

            if !no_tray {
                tray::spawn_tray(Arc::clone(&state), Arc::clone(&shutdown));
            }

            if open_browser {
                let auth_url = state.issue_auth_url();
                let open_state = Arc::clone(&state);
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                    tracing::info!(url = %open_state.proxy_url(), "opening config UI in default browser");
                    let _ = open::that(auth_url);
                });
            }

            if launch {
                let launch_state = Arc::clone(&state);
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    let cfg = launch_state.config_snapshot();
                    if let Err(err) = launch_with_proxy(
                        cfg.antigravity_resources.as_deref(),
                        &launch_state.proxy_url(),
                    ) {
                        tracing::error!(error = %err, "auto-launch failed");
                    }
                });
            }

            serve(state, shutdown).await
        }
    }
}
