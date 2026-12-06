use serde::{Deserialize, Serialize};

use crate::config;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub friendly_name: String,
    pub http_port: u16,
    pub auto_start: bool,
    pub start_minimized: bool,
    /// 关闭窗口时收进托盘而不是退出；关闭即退出是本产品的破坏性动作，默认开启。
    #[serde(default = "default_close_to_tray")]
    pub close_to_tray: bool,
    /// 唤出/隐藏主窗口的全局快捷键，例如 `Ctrl+Alt+L`。
    #[serde(default = "default_show_shortcut")]
    pub show_shortcut: String,
}

fn default_close_to_tray() -> bool {
    true
}

fn default_show_shortcut() -> String {
    config::DEFAULT_SHOW_SHORTCUT.to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            friendly_name: config::DEFAULT_FRIENDLY_NAME.to_string(),
            http_port: config::DEFAULT_HTTP_PORT,
            auto_start: false,
            start_minimized: false,
            close_to_tray: default_close_to_tray(),
            show_shortcut: default_show_shortcut(),
        }
    }
}

impl Settings {
    pub fn normalized(mut self) -> Self {
        self.friendly_name = self
            .friendly_name
            .trim()
            .chars()
            .take(config::MAX_FRIENDLY_NAME_LEN)
            .collect();
        if self.friendly_name.is_empty() {
            self.friendly_name = config::DEFAULT_FRIENDLY_NAME.to_string();
        }

        self.show_shortcut = crate::domain::normalize_shortcut(&self.show_shortcut)
            .unwrap_or_else(default_show_shortcut);

        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_empty_values_to_defaults() {
        let settings = Settings {
            friendly_name: "   ".to_string(),
            ..Settings::default()
        }
        .normalized();

        assert_eq!(settings.friendly_name, config::DEFAULT_FRIENDLY_NAME);
    }

    #[test]
    fn truncates_long_friendly_name_by_chars() {
        let settings = Settings {
            friendly_name: "名".repeat(config::MAX_FRIENDLY_NAME_LEN + 20),
            ..Settings::default()
        }
        .normalized();

        assert_eq!(
            settings.friendly_name.chars().count(),
            config::MAX_FRIENDLY_NAME_LEN
        );
    }

    #[test]
    fn invalid_shortcut_falls_back_to_default() {
        let settings = Settings {
            show_shortcut: "Ctrl".to_string(),
            ..Settings::default()
        }
        .normalized();

        assert_eq!(settings.show_shortcut, config::DEFAULT_SHOW_SHORTCUT);
    }

    #[test]
    fn shortcut_is_canonicalized() {
        let settings = Settings {
            show_shortcut: " shift + ctrl + l ".to_string(),
            ..Settings::default()
        }
        .normalized();

        assert_eq!(settings.show_shortcut, "Ctrl+Shift+L");
    }
}
