use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tracing::debug;

use super::locale::{self, TrayLabels};
use super::window;
use crate::{config, platform};

/// Tray menu item ids, shared by menu construction and event matching.
const MENU_ID_SHOW: &str = "show";
const MENU_ID_QUIT: &str = "quit";

fn build_menu(app: &AppHandle, labels: TrayLabels) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItem::with_id(app, MENU_ID_SHOW, labels.show, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_ID_QUIT, labels.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&show, &quit])
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let labels = TrayLabels::for_locale(&locale::ui_locale());
    let menu = build_menu(app, labels)?;
    let menu_on_left_click = platform::tray_menu_on_left_click();

    let mut builder = TrayIconBuilder::with_id(config::TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(menu_on_left_click)
        .tooltip(config::APP_NAME)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_ID_SHOW => {
                debug!("tray: show main window");
                window::show_main_window(app);
            }
            MENU_ID_QUIT => {
                debug!("tray: quit requested");
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(move |tray, event| {
            if menu_on_left_click {
                return;
            }
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                debug!("tray: icon clicked, showing main window");
                window::show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

/// 界面语言变化后同步托盘菜单和播放器选择窗口的标题。
/// 托盘还没建好时静默跳过：下次创建托盘会读取最新的语言。
pub fn apply_locale(app: &AppHandle, locale: &str) {
    if !locale::set_ui_locale(locale) {
        return;
    }

    let labels = TrayLabels::for_locale(locale);
    if let Some(tray) = app.tray_by_id(config::TRAY_ID) {
        match build_menu(app, labels) {
            Ok(menu) => {
                if let Err(error) = tray.set_menu(Some(menu)) {
                    tracing::warn!("unable to update tray menu: {error}");
                }
            }
            Err(error) => tracing::warn!("unable to build localized tray menu: {error}"),
        }
    }

    if let Some(picker) = app.get_webview_window(window::PICKER_LABEL) {
        let _ = picker.set_title(locale::picker_window_title(locale));
    }
}
