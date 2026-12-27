//! System tray icon with Open Config, Launch Antigravity, Master Mode toggle, and Quit.

#[cfg(feature = "tray")]
use std::sync::Arc;

#[cfg(feature = "tray")]
use tokio::sync::Notify;

#[cfg(feature = "tray")]
use crate::AppState;

/// Spawn the OS system tray loop on a dedicated thread and return its join handle so the
/// caller can wait for clean tray icon teardown before exiting.
///
/// Clicking **Quit** removes the tray icon and triggers `shutdown`.
#[cfg(feature = "tray")]
#[must_use]
pub fn spawn_tray(state: Arc<AppState>, shutdown: Arc<Notify>) -> Option<std::thread::JoinHandle<()>> {
    let rt_handle = tokio::runtime::Handle::try_current().ok();
    Some(std::thread::spawn(move || {
        if let Err(err) = run_tray_loop(state, shutdown, rt_handle) {
            tracing::warn!(error = %err, "system tray unavailable; running headless");
        }
    }))
}

#[cfg(not(feature = "tray"))]
#[must_use]
pub fn spawn_tray(
    _state: std::sync::Arc<crate::AppState>,
    _shutdown: std::sync::Arc<tokio::sync::Notify>,
) -> Option<std::thread::JoinHandle<()>> {
    None
}

#[cfg(feature = "tray")]
fn run_tray_loop(
    state: Arc<AppState>,
    shutdown: Arc<Notify>,
    rt_handle: Option<tokio::runtime::Handle>,
) -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let mut last_mode = state.config_snapshot().master_mode;
    let menu = Menu::new();
    let item_open = MenuItem::new("Open Control Panel", true, None);
    let item_launch = MenuItem::new("Launch Antigravity", true, None);
    let item_toggle = MenuItem::new(mode_toggle_label(last_mode), true, None);
    let item_update = MenuItem::new("Check for Updates", true, None);
    let item_quit = MenuItem::new("Quit agy-bridge", true, None);

    menu.append(&item_open)?;
    menu.append(&item_launch)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item_toggle)?;
    menu.append(&item_update)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item_quit)?;

    let icon = Icon::from_rgba(build_icon_rgba(), 32, 32)?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("agy-bridge — Antigravity Gemini Bridge")
        .with_icon(icon)
        .build()?;

    let open_id = item_open.id().clone();
    let launch_id = item_launch.id().clone();
    let toggle_id = item_toggle.id().clone();
    let update_id = item_update.id().clone();
    let quit_id = item_quit.id().clone();

    let rx = MenuEvent::receiver();
    let mut quit_requested = false;

    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, TranslateMessage, WM_QUIT,
        };

        #[expect(
            unsafe_code,
            reason = "GetCurrentThreadId returns the Win32 thread ID so shutdown can wake the blocking GetMessageW loop"
        )]
        // SAFETY: GetCurrentThreadId has no preconditions and always returns the calling thread's ID.
        let thread_id = unsafe { GetCurrentThreadId() };
        if let Some(handle) = rt_handle.clone() {
            let shutdown_state = Arc::clone(&state);
            handle.spawn(async move {
                shutdown_state.wait_shutdown().await;
                #[expect(
                    unsafe_code,
                    reason = "PostThreadMessageW(WM_QUIT) exits GetMessageW cleanly so the TrayIcon drops without leaving a ghost taskbar icon"
                )]
                // SAFETY: Posting WM_QUIT to our own tray thread ID is safe; failure after thread exit is benign.
                unsafe {
                    let _ = PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
                }
            });
        }

        if !state.is_shutting_down() {
            #[expect(
                unsafe_code,
                reason = "Win32 tray icon requires pumping thread messages via GetMessageW"
            )]
            // SAFETY: MSG is a plain Win32 C struct where all-zero is a valid initial state before GetMessageW populates it.
            let mut msg: MSG = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
            loop {
                #[expect(
                    unsafe_code,
                    reason = "Blocking GetMessageW avoids idle CPU wakeups while servicing Win32 tray events"
                )]
                // SAFETY: Blocking Win32 message pump on the thread that created the TrayIcon.
                let got = unsafe { GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) };
                if got <= 0 {
                    break;
                }
                #[expect(
                    unsafe_code,
                    reason = "TranslateMessage and DispatchMessageW deliver Win32 menu commands to tray-icon"
                )]
                // SAFETY: `msg` was initialized by `GetMessageW` above.
                unsafe {
                    TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
                while let Ok(event) = rx.try_recv() {
                    if handle_menu_event(
                        &event.id,
                        &open_id,
                        &launch_id,
                        &toggle_id,
                        &update_id,
                        &quit_id,
                        &item_toggle,
                        &mut last_mode,
                        rt_handle.as_ref(),
                        &state,
                    ) {
                        quit_requested = true;
                        break;
                    }
                }
                sync_toggle_label(&item_toggle, &mut last_mode, &state);
                if quit_requested || state.is_shutting_down() {
                    break;
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        loop {
            if state.is_shutting_down() {
                break;
            }
            match rx.recv_timeout(std::time::Duration::from_millis(250)) {
                Ok(event) => {
                    if handle_menu_event(
                        &event.id,
                        &open_id,
                        &launch_id,
                        &toggle_id,
                        &update_id,
                        &quit_id,
                        &item_toggle,
                        &mut last_mode,
                        rt_handle.as_ref(),
                        &state,
                    ) {
                        quit_requested = true;
                        break;
                    }
                }
                Err(crossbeam_or_timeout) => {
                    if format!("{crossbeam_or_timeout:?}").contains("Disconnected") {
                        break;
                    }
                    sync_toggle_label(&item_toggle, &mut last_mode, &state);
                }
            }
        }
    }

    // Explicitly remove the OS tray icon BEFORE notifying shutdown so the main process cannot
    // exit and leave behind a ghost icon.
    drop(tray);
    if quit_requested {
        state.request_shutdown();
        shutdown.notify_waiters();
    }

    Ok(())
}

#[cfg(feature = "tray")]
fn mode_toggle_label(mode: crate::config::MasterMode) -> &'static str {
    match mode {
        crate::config::MasterMode::Remote => "Mode: Remote (switch to Account)",
        crate::config::MasterMode::Account => "Mode: Account (switch to Remote)",
    }
}

#[cfg(feature = "tray")]
fn sync_toggle_label(
    item_toggle: &tray_icon::menu::MenuItem,
    last_mode: &mut crate::config::MasterMode,
    state: &Arc<AppState>,
) {
    let current = state.config_snapshot().master_mode;
    if current != *last_mode {
        item_toggle.set_text(mode_toggle_label(current));
        *last_mode = current;
    }
}

#[cfg(feature = "tray")]
fn open_url_async(url: String, label: &'static str) {
    std::thread::spawn(move || {
        if let Err(err) = open::that(&url) {
            tracing::warn!(target_label = label, error = %err, "failed to open URL from tray menu");
        }
    });
}

#[cfg(feature = "tray")]
#[allow(clippy::too_many_arguments)]
fn handle_menu_event(
    clicked: &tray_icon::menu::MenuId,
    open_id: &tray_icon::menu::MenuId,
    launch_id: &tray_icon::menu::MenuId,
    toggle_id: &tray_icon::menu::MenuId,
    update_id: &tray_icon::menu::MenuId,
    quit_id: &tray_icon::menu::MenuId,
    item_toggle: &tray_icon::menu::MenuItem,
    last_mode: &mut crate::config::MasterMode,
    rt_handle: Option<&tokio::runtime::Handle>,
    state: &Arc<AppState>,
) -> bool {
    if clicked == open_id {
        open_url_async(state.issue_auth_url(), "control_panel");
    } else if clicked == launch_id {
        let launch_state = Arc::clone(state);
        std::thread::spawn(move || {
            if let Err(err) = launch_state.launch_antigravity_app() {
                tracing::error!(error = %err, "tray launch failed");
            }
        });
    } else if clicked == toggle_id {
        match state.mutate_config(|cfg| {
            let next = match cfg.master_mode {
                crate::config::MasterMode::Remote => crate::config::MasterMode::Account,
                crate::config::MasterMode::Account => crate::config::MasterMode::Remote,
            };
            cfg.master_mode = next;
            Ok((true, next))
        }) {
            Ok(next) => {
                item_toggle.set_text(mode_toggle_label(next));
                *last_mode = next;
                tracing::info!(mode = ?next, "switched master mode from tray menu");
            }
            Err(err) => {
                tracing::error!(error = %err, "tray mode toggle failed");
            }
        }
    } else if clicked == update_id {
        if let Some(handle) = rt_handle {
            let update_state = Arc::clone(state);
            handle.spawn(async move {
                let status = update_state.updater.check_now(&update_state.http).await;
                if let Some(err) = status.error {
                    tracing::warn!(error = %err, "tray update check failed");
                } else {
                    tracing::info!(
                        state = ?status.state,
                        latest = status.latest_version.as_deref().unwrap_or(""),
                        "tray update check completed"
                    );
                }
            });
        } else {
            tracing::warn!("tray update check skipped: tokio runtime handle unavailable");
        }
        open_url_async(format!("{}#settings", state.issue_auth_url()), "settings");
    } else if clicked == quit_id {
        return true;
    }
    false
}

/// Embedded 32x32 monochrome Antigravity Bridge RGBA icon matching `web/icon.svg`.
#[cfg(feature = "tray")]
fn build_icon_rgba() -> Vec<u8> {
    include_bytes!("../assets/tray-32.rgba").to_vec()
}
