use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing::{debug, warn};

use crate::config;

pub const PICKER_LABEL: &str = "picker";

const PICKER_WIDTH: f64 = 360.0;
const PICKER_HEIGHT: f64 = PICKER_WIDTH * 16.0 / 9.0;

/// 启动时是否应把主窗口显示出来。`startMinimized` 为真时保持隐藏，
/// 首帧通知与兜底定时器都不能把它弹出来。
static REVEAL_ON_READY: AtomicBool = AtomicBool::new(false);
/// 前端是否已经报告首帧；兜底定时器只在这个标志仍为 false 时才接管。
pub static FRONTEND_READY: AtomicBool = AtomicBool::new(false);

pub fn set_reveal_on_ready(enabled: bool) {
    REVEAL_ON_READY.store(enabled, Ordering::Relaxed);
}

pub fn reveal_on_ready() -> bool {
    REVEAL_ON_READY.load(Ordering::Relaxed)
}

/// 把窗口拉回前台：显示、取消最小化、拿焦点。
///
/// 最小化的窗口算“未显示”：直接 `show` 会保持最小化状态，必须先 `unminimize`。
/// 窗口操作的失败在这里统一忽略——窗口可能正在销毁，调用方也无力补救。
fn focus_window(window: &WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// 显示并聚焦指定窗口。窗口不存在时静默返回，调用方无需重复判空。
pub fn reveal_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        focus_window(&window);
    }
}

/// 隐藏指定窗口。窗口不存在时静默返回。
pub fn hide_window(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.hide();
    }
}

/// 显示主窗口。托盘菜单、托盘图标点击和单实例回调都走这里。
pub fn show_main_window(app: &AppHandle) {
    reveal_window(app, config::MAIN_WINDOW_LABEL);
}

/// 主窗口首帧渲染完成后显示。
///
/// 启动时主窗口以 `visible: false` 创建，前端应用完主题、画出第一帧再调用这里，
/// 浅色主题的用户就不会先看到一帧深色底。`theme` 同时用来校正窗口底色，
/// 这样窗口显示后到下一次重绘之间也不会露出配置里的深色。
pub fn reveal_main_window(app: &AppHandle, theme: Option<&str>) {
    if !reveal_on_ready() {
        return;
    }
    let Some(window) = app.get_webview_window(config::MAIN_WINDOW_LABEL) else {
        return;
    };
    if let Some(color) = theme.and_then(background_for_theme) {
        let _ = window.set_background_color(Some(color));
    }
    focus_window(&window);
}

/// 全局快捷键的行为：窗口已显示则隐藏，否则拉回前台。
pub fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(config::MAIN_WINDOW_LABEL) else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    if visible && !minimized {
        debug!("hiding main window");
        let _ = window.hide();
        // 用户主动收起窗口后，不再允许首帧通知/兜底定时器把它弹出。
        REVEAL_ON_READY.store(false, Ordering::Relaxed);
        return;
    }
    debug!("showing main window");
    focus_window(&window);
}

/// 与 `--bg` 保持一致：亮色 `#f2f2f4`，暗色 `#111113`。
fn background_for_theme(theme: &str) -> Option<tauri::window::Color> {
    match theme {
        "light" => Some(tauri::window::Color(0xf2, 0xf2, 0xf4, 0xff)),
        "dark" => Some(tauri::window::Color(0x11, 0x11, 0x13, 0xff)),
        _ => None,
    }
}

/// Opens (or brings back) the standalone cast picker window. The window loads
/// the same frontend bundle at `#/picker`; it is intentionally separate from
/// the main window so the choice is never an in-app modal.
pub fn show_cast_picker(app: &AppHandle) {
    debug!("showing cast picker window");
    if app.get_webview_window(PICKER_LABEL).is_some() {
        reveal_window(app, PICKER_LABEL);
        return;
    }

    let built = WebviewWindowBuilder::new(
        app,
        PICKER_LABEL,
        WebviewUrl::App("index.html#/picker".into()),
    )
    .title(super::locale::picker_window_title(
        &super::locale::ui_locale(),
    ))
    .background_color(tauri::window::Color(0x11, 0x11, 0x13, 0xff))
    .inner_size(PICKER_WIDTH, PICKER_HEIGHT)
    .resizable(false)
    .decorations(false)
    .browser_accelerator_keys(false)
    .zoom_hotkeys_enabled(false)
    .skip_taskbar(true)
    .center()
    .visible(false)
    .build();

    match built {
        Ok(window) => {
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => warn!("unable to open cast picker window: {error}"),
    }
}

/// Destroys the picker window. `destroy` skips the close-requested event so
/// closing the picker never loops back into the dismiss command.
pub fn close_cast_picker(app: &AppHandle) {
    debug!("closing cast picker window");
    if let Some(window) = app.get_webview_window(PICKER_LABEL) {
        let _ = window.destroy();
    }
}
