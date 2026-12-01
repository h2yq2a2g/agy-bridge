//! System tray icon with Open Config, Launch Antigravity, Master Mode toggle, and Quit.

#[cfg(feature = "tray")]
use std::sync::Arc;

#[cfg(feature = "tray")]
use tokio::sync::Notify;

#[cfg(feature = "tray")]
use crate::AppState;

/// Spawn the OS system tray loop on a dedicated thread.
///
/// Clicking **Quit** triggers `shutdown`.
#[cfg(feature = "tray")]
pub fn spawn_tray(state: Arc<AppState>, shutdown: Arc<Notify>) {
    std::thread::spawn(move || {
        if let Err(err) = run_tray_loop(state, shutdown) {
            tracing::warn!(error = %err, "system tray unavailable; running headless");
        }
    });
}

#[cfg(not(feature = "tray"))]
pub fn spawn_tray(_state: std::sync::Arc<crate::AppState>, _shutdown: std::sync::Arc<tokio::sync::Notify>) {}

#[cfg(feature = "tray")]
fn run_tray_loop(state: Arc<AppState>, shutdown: Arc<Notify>) -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let menu = Menu::new();
    let item_open = MenuItem::new("Open Config (Browser)", true, None);
    let item_launch = MenuItem::new("Launch Antigravity", true, None);
    let item_toggle = MenuItem::new("Switch Mode: Remote ↔ Account", true, None);
    let item_quit = MenuItem::new("Quit agy-bridge", true, None);

    menu.append(&item_open)?;
    menu.append(&item_launch)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item_toggle)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item_quit)?;

    let icon = Icon::from_rgba(build_icon_rgba(), 16, 16)?;
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("agy-bridge — Antigravity Gemini Bridge")
        .with_icon(icon)
        .build()?;

    let open_id = item_open.id().clone();
    let launch_id = item_launch.id().clone();
    let toggle_id = item_toggle.id().clone();
    let quit_id = item_quit.id().clone();

    let rx = MenuEvent::receiver();

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
        };
        #[expect(
            unsafe_code,
            reason = "Win32 tray icon requires pumping thread messages via PeekMessageW"
        )]
        // SAFETY: MSG is a plain Win32 C struct where all-zero is a valid initial state before PeekMessageW populates it.
        let mut msg: MSG = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
        loop {
            #[expect(
                unsafe_code,
                reason = "Win32 tray icon requires pumping thread messages via PeekMessageW"
            )]
            // SAFETY: Non-blocking Win32 message pump on the thread that created the TrayIcon.
            unsafe {
                while PeekMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
            }
            if let Ok(event) = rx.try_recv()
                && handle_menu_event(&event.id, &open_id, &launch_id, &toggle_id, &quit_id, &state, &shutdown)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[cfg(not(windows))]
    {
        while let Ok(event) = rx.recv() {
            if handle_menu_event(&event.id, &open_id, &launch_id, &toggle_id, &quit_id, &state, &shutdown) {
                break;
            }
        }
    }

    Ok(())
}

#[cfg(feature = "tray")]
fn handle_menu_event(
    clicked: &tray_icon::menu::MenuId,
    open_id: &tray_icon::menu::MenuId,
    launch_id: &tray_icon::menu::MenuId,
    toggle_id: &tray_icon::menu::MenuId,
    quit_id: &tray_icon::menu::MenuId,
    state: &Arc<AppState>,
    shutdown: &Arc<Notify>,
) -> bool {
    if clicked == open_id {
        let url = state.issue_auth_url();
        let _ = open::that(url);
    } else if clicked == launch_id {
        let cfg = state.config_snapshot();
        if let Err(err) = crate::antigravity::launch_with_proxy(
            cfg.antigravity_resources.as_deref(),
            &state.proxy_url(),
        ) {
            tracing::error!(error = %err, "tray launch failed");
        }
    } else if clicked == toggle_id {
        let mut cfg = state.config_snapshot();
        cfg.master_mode = match cfg.master_mode {
            crate::config::MasterMode::Remote => crate::config::MasterMode::Account,
            crate::config::MasterMode::Account => crate::config::MasterMode::Remote,
        };
        let _ = state.update_config(cfg);
    } else if clicked == quit_id {
        shutdown.notify_waiters();
        return true;
    }
    false
}

/// Generate a crisp 16x16 emerald-on-obsidian bridge glyph RGBA icon without external assets.
#[cfg(feature = "tray")]
fn build_icon_rgba() -> Vec<u8> {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16usize {
        for x in 0..16usize {
            let idx = (y * 16 + x) * 4;
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            let arch = (y == 6 && (3..=12).contains(&x))
                || (y == 7 && (2..=13).contains(&x))
                || ((x == 4 || x == 11) && (7..=12).contains(&y))
                || (y == 11 && (3..=12).contains(&x));
            let (r, g, b, a) = if arch {
                (16, 185, 129, 255) // emerald-500
            } else if border {
                (45, 52, 64, 255)
            } else {
                (15, 19, 25, 255) // obsidian
            };
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }
    rgba
}
