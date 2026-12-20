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
    let rt_handle = tokio::runtime::Handle::try_current().ok();
    std::thread::spawn(move || {
        if let Err(err) = run_tray_loop(state, shutdown, rt_handle) {
            tracing::warn!(error = %err, "system tray unavailable; running headless");
        }
    });
}

#[cfg(not(feature = "tray"))]
pub fn spawn_tray(_state: std::sync::Arc<crate::AppState>, _shutdown: std::sync::Arc<tokio::sync::Notify>) {}

#[cfg(feature = "tray")]
fn run_tray_loop(
    state: Arc<AppState>,
    shutdown: Arc<Notify>,
    rt_handle: Option<tokio::runtime::Handle>,
) -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let menu = Menu::new();
    let item_open = MenuItem::new("Open Config (Browser)", true, None);
    let item_launch = MenuItem::new("Launch Antigravity", true, None);
    let item_toggle = MenuItem::new("Switch Mode: Remote ↔ Account", true, None);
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
    let _tray = TrayIconBuilder::new()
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
        if let Some(handle) = rt_handle {
            let shutdown_rx = Arc::clone(&shutdown);
            handle.spawn(async move {
                shutdown_rx.notified().await;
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
                    &state,
                    &shutdown,
                ) {
                    return Ok(());
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        while let Ok(event) = rx.recv() {
            if handle_menu_event(
                &event.id,
                &open_id,
                &launch_id,
                &toggle_id,
                &update_id,
                &quit_id,
                &state,
                &shutdown,
            ) {
                break;
            }
        }
    }

    Ok(())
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
    state: &Arc<AppState>,
    shutdown: &Arc<Notify>,
) -> bool {
    if clicked == open_id {
        let url = state.issue_auth_url();
        let _ = open::that(url);
    } else if clicked == launch_id {
        let launch_state = Arc::clone(state);
        std::thread::spawn(move || {
            if let Err(err) = launch_state.launch_antigravity_app() {
                tracing::error!(error = %err, "tray launch failed");
            }
        });
    } else if clicked == toggle_id {
        if let Err(err) = state.mutate_config(|cfg| {
            cfg.master_mode = match cfg.master_mode {
                crate::config::MasterMode::Remote => crate::config::MasterMode::Account,
                crate::config::MasterMode::Account => crate::config::MasterMode::Remote,
            };
            Ok((true, ()))
        }) {
            tracing::error!(error = %err, "tray mode toggle failed");
        }
    } else if clicked == update_id {
        let url = format!("{}#settings", state.issue_auth_url());
        let _ = open::that(url);
    } else if clicked == quit_id {
        shutdown.notify_waiters();
        return true;
    }
    false
}

/// Embedded 32x32 monochrome Antigravity Bridge RGBA icon matching `web/icon.svg`.
#[cfg(feature = "tray")]
fn build_icon_rgba() -> Vec<u8> {
    include_bytes!("../assets/tray-32.rgba").to_vec()
}
