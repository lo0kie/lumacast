//! 界面语言的唯一来源。
//!
//! 托盘菜单文案、播放器选择窗口标题都从这里取，窗口模块不再反向依赖托盘模块。
//! 语言标签的“默认值”只有 `config::DEFAULT_UI_LOCALE` 一个来源，
//! 这里不重复写字面量：新增语言时改常量、补一条文案表即可。

use std::sync::{Mutex, OnceLock};

use crate::config;

/// 托盘菜单里的两条动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayLabels {
    pub show: &'static str,
    pub quit: &'static str,
}

impl TrayLabels {
    /// 跟随界面语言。新增语言时在这里补分支，而不是把文案散到调用方。
    pub fn for_locale(locale: &str) -> Self {
        if is_default_locale(locale) {
            Self {
                show: "显示主窗口",
                quit: "退出 LumaCast",
            }
        } else {
            Self {
                show: "Show LumaCast",
                quit: "Quit LumaCast",
            }
        }
    }
}

/// 播放器选择窗口的标题，跟随界面语言。
pub fn picker_window_title(locale: &str) -> &'static str {
    if is_default_locale(locale) {
        "选择播放器"
    } else {
        "Select Player"
    }
}

/// 是否是应用默认（简体中文）界面语言。
///
/// 以 `config::DEFAULT_UI_LOCALE` 为准，命令层收到的其它标签一律按英文处理，
/// 与前端实际可选的界面语言保持一致。
pub fn is_default_locale(locale: &str) -> bool {
    locale == config::DEFAULT_UI_LOCALE
}

fn current_locale() -> &'static Mutex<String> {
    static LOCALE: OnceLock<Mutex<String>> = OnceLock::new();
    LOCALE.get_or_init(|| Mutex::new(config::DEFAULT_UI_LOCALE.to_string()))
}

fn lock_locale() -> std::sync::MutexGuard<'static, String> {
    current_locale()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 当前界面语言，供托盘菜单和窗口标题使用。
pub fn ui_locale() -> String {
    lock_locale().clone()
}

/// 记录前端同步过来的界面语言，返回是否发生了变化。
///
/// 没有变化时调用方可以跳过重建菜单这类开销较大的动作。
pub fn set_ui_locale(locale: &str) -> bool {
    let mut current = lock_locale();
    if *current == locale {
        return false;
    }
    *current = locale.to_string();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configured_default_locale_is_recognized() {
        assert!(is_default_locale(config::DEFAULT_UI_LOCALE));
        assert!(!is_default_locale("en-US"));
        assert!(!is_default_locale(""));
    }

    #[test]
    fn copy_follows_the_default_locale() {
        let localized = TrayLabels::for_locale(config::DEFAULT_UI_LOCALE);
        let fallback = TrayLabels::for_locale("en-US");
        assert_ne!(localized, fallback);
        assert_eq!(picker_window_title(config::DEFAULT_UI_LOCALE), "选择播放器");
        assert_eq!(picker_window_title("en-US"), "Select Player");
    }
}
