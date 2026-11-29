use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuEvent, SubmenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

/// Menu item ids.
pub const MENU_OPEN_WORKSPACE: &str = "open_workspace";
pub const MENU_SHOW_HIDE: &str = "show_hide";
pub const MENU_PROFILE_MINIMAL: &str = "profile_minimal";
pub const MENU_PROFILE_MEDIA: &str = "profile_media";
pub const MENU_PROFILE_GAMING: &str = "profile_gaming";
pub const MENU_PROFILE_PRODUCTIVITY: &str = "profile_productivity";
pub const MENU_SETTINGS: &str = "settings";
pub const MENU_QUIT: &str = "quit";

/// Number of top-level entries in the redesigned NEXORA 2.0 tray menu.
pub const MENU_ITEM_COUNT: usize = 7;

static TRAY_BUILT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
pub struct TrayStatus {
    pub active: bool,
    pub items: usize,
}

/// Real status: `active` is true only once the tray icon was actually
/// built in this process; `items` is the menu entry count (0 before that).
pub fn status() -> TrayStatus {
    let active = TRAY_BUILT.load(Ordering::SeqCst);
    TrayStatus {
        active,
        items: if active { MENU_ITEM_COUNT } else { 0 },
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        match window.is_visible() {
            Ok(true) => {
                let _ = window.hide();
            }
            Ok(false) => {
                let _ = window.show();
                let _ = window.set_focus();
            }
            Err(_) => {
                let _ = window.show();
            }
        }
    }
}

fn open_workspace(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
    }
    let _ = app.emit("tray-open-workspace", ());
}

/// Quits NEXORA cleanly without touching the native Windows Taskbar.
pub fn quit(app: &AppHandle) {
    crate::updater::prepare_for_update_exit("tray-quit");
    app.exit(0);
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().0.as_str() {
        MENU_OPEN_WORKSPACE => open_workspace(app),
        MENU_SHOW_HIDE => toggle_main_window(app),
        MENU_PROFILE_MINIMAL => {
            let _ = app.emit("tray-select-profile", "minimal");
        }
        MENU_PROFILE_MEDIA => {
            let _ = app.emit("tray-select-profile", "media");
        }
        MENU_PROFILE_GAMING => {
            let _ = app.emit("tray-select-profile", "gaming");
        }
        MENU_PROFILE_PRODUCTIVITY => {
            let _ = app.emit("tray-select-profile", "productivity");
        }
        MENU_SETTINGS => crate::open_settings_window(app),
        MENU_QUIT => quit(app),
        _ => {}
    }
}

/// Builds the lightweight NEXORA 2.0 system tray icon and menu:
/// - Open Workspace
/// - Toggle Island
/// - Profiles submenu (Minimal, Media, Gaming, Productivity)
/// - Open NEXORA Studio
/// - Exit NEXORA
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let profiles_submenu = SubmenuBuilder::new(app, "Profiles")
        .text(MENU_PROFILE_MINIMAL, "Minimal")
        .text(MENU_PROFILE_MEDIA, "Media")
        .text(MENU_PROFILE_GAMING, "Gaming")
        .text(MENU_PROFILE_PRODUCTIVITY, "Productivity")
        .build()?;

    let menu = MenuBuilder::new(app)
        .text(MENU_OPEN_WORKSPACE, "Open Workspace")
        .text(MENU_SHOW_HIDE, "Toggle Island")
        .separator()
        .item(&profiles_submenu)
        .text(MENU_SETTINGS, "Open NEXORA Studio")
        .separator()
        .text(MENU_QUIT, "Exit NEXORA")
        .build()?;

    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;
    TrayIconBuilder::new()
        .menu(&menu)
        .icon(icon)
        .tooltip("NEXORA 2.0")
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state,
                ..
            } = event
            {
                if button == MouseButton::Left && button_state == MouseButtonState::Up {
                    toggle_main_window(tray.app_handle());
                }
            }
        })
        .build(app)?;
    TRAY_BUILT.store(true, Ordering::SeqCst);
    Ok(())
}
