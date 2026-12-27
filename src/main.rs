//! CLI and GUI-subsystem entrypoint for `agy-bridge`.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::Arc;

use clap::{Parser, Subcommand};
use tokio::sync::Notify;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use agy_bridge::antigravity::{detect_status, launch_with_proxy_detailed};
use agy_bridge::config::ConfigStore;
use agy_bridge::logs::{RuntimeLog, RuntimeLogLayer};
use agy_bridge::{AppState, serve_with_listener, tray, updater};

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
    /// Read a JSON BridgeConfig from stdin, encrypt secrets locally, and persist atomically
    ImportConfig,
}

#[cfg(windows)]
fn attach_parent_console_if_cli() {
    // Only attach when invoked with explicit CLI flags/subcommands from an existing terminal;
    // double-clicking or starting from Windows Startup never spawns a console window.
    let wants_console = std::env::args().skip(1).any(|arg| {
        matches!(
            arg.as_str(),
            "status"
                | "launch"
                | "import-config"
                | "--no-tray"
                | "--help"
                | "-h"
                | "--version"
                | "-V"
                | "help"
        )
    });
    if wants_console {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        #[expect(
            unsafe_code,
            reason = "AttachConsole attaches stdio to an existing parent terminal for CLI subcommands under windows_subsystem=windows"
        )]
        // SAFETY: ATTACH_PARENT_PROCESS is a standard Win32 sentinel; failure is benign when no parent console exists.
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    #[cfg(windows)]
    attach_parent_console_if_cli();

    let runtime_logs = Arc::new(RuntimeLog::new());
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .with(RuntimeLogLayer::new(Arc::clone(&runtime_logs)))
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
            let proxy_url = agy_bridge::format_proxy_url(&cfg.server.host, cfg.server.port);
            let status = detect_status(cfg.antigravity_resources.as_deref(), &proxy_url);
            println!("{}", serde_json::to_string_pretty(&status)?);
            println!("Config: {}", store.config_path().display());
            Ok(())
        }
        Commands::ImportConfig => {
            use std::io::Read;
            let mut raw = String::new();
            std::io::stdin().read_to_string(&mut raw)?;
            let incoming: agy_bridge::config::BridgeConfig = serde_json::from_str(&raw)?;
            store.save(&incoming)?;
            println!("ok");
            Ok(())
        }
        Commands::Launch => {
            let cfg = store.load()?;
            let proxy_url = agy_bridge::format_proxy_url(&cfg.server.host, cfg.server.port);
            let launched = launch_with_proxy_detailed(
                cfg.antigravity_resources.as_deref(),
                &proxy_url,
                None,
                None,
                cfg.hook_aicode_endpoint,
                cfg.hook_baicode_prediction_endpoint,
            )?;
            println!("Launched {} -> {proxy_url}", launched.executable);
            Ok(())
        }
        Commands::Serve {
            open: open_browser,
            no_tray,
            launch,
        } => {
            let shutdown = Arc::new(Notify::new());
            let state = Arc::new(AppState::with_runtime(
                store,
                true,
                Arc::clone(&runtime_logs),
                Arc::clone(&shutdown),
            )?);

            // Bind the single-instance listening socket BEFORE spawning tray, updater,
            // monitor, browser-open, or auto-launch tasks so a duplicate launch exits cleanly.
            let cfg = state.config_snapshot();
            let addr = agy_bridge::resolve_bind_addr(&cfg.server.host, cfg.server.port)?;
            let listener = tokio::net::TcpListener::bind(addr).await?;
            let actual_port = listener.local_addr()?.port();
            state.set_bound_endpoint(cfg.server.host.clone(), actual_port);

            updater::spawn_background_checks(Arc::clone(&state));
            state.spawn_antigravity_monitor();

            let tray_handle = if !no_tray {
                tray::spawn_tray(Arc::clone(&state), Arc::clone(&shutdown))
            } else {
                None
            };

            if open_browser {
                let open_state = Arc::clone(&state);
                tokio::spawn(async move {
                    tokio::select! {
                        () = open_state.wait_shutdown() => return,
                        () = open_state.wait_ready() => {}
                    }
                    if open_state.is_shutting_down() {
                        return;
                    }
                    let auth_url = open_state.issue_auth_url();
                    tracing::info!(url = %open_state.proxy_url(), "opening config UI in default browser");
                    let _ = open::that(auth_url);
                });
            }

            if launch {
                let launch_state = Arc::clone(&state);
                tokio::spawn(async move {
                    tokio::select! {
                        () = launch_state.wait_shutdown() => return,
                        () = launch_state.wait_ready() => {}
                    }
                    if launch_state.is_shutting_down() {
                        return;
                    }
                    match tokio::task::spawn_blocking(move || launch_state.launch_antigravity_app())
                        .await
                    {
                        Ok(Ok(_)) => {}
                        Ok(Err(err)) => tracing::error!(error = %err, "auto-launch failed"),
                        Err(err) => tracing::error!(error = %err, "auto-launch task failed"),
                    }
                });
            }

            let serve_res = serve_with_listener(Arc::clone(&state), listener, shutdown).await;
            state.request_shutdown();
            if let Some(handle) = tray_handle {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_millis(800),
                    tokio::task::spawn_blocking(move || {
                        let _ = handle.join();
                    }),
                )
                .await;
            }
            serve_res
        }
    }
}
