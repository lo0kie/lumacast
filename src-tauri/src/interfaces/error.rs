use serde::Serialize;

use crate::application::configure::ConfigureError;
use crate::error::PlayerError;

/// 命令层错误码的唯一来源。
///
/// `as_str()` 的返回值就是前端拿到的 `code`，属于对外契约：改名等于改接口。
/// 播放器相关的取值与 `PlayerError` 的 serde tag（`src/contracts/player.ts` 的
/// `PLAYER_ERROR_CODES`）逐字一致，命令层不再另起一套 `player_*` 前缀。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandErrorCode {
    // 播放器域：与 PlayerError 的 serde tag 一一对应。
    NotFound,
    NotRunning,
    IpcTimeout,
    UnknownPlayer,
    Unsupported,
    UnsupportedPlatform,
    Other,
    Io,
    // 命令层自有：设置、设备、快捷键、插件、缓存、日志。
    Internal,
    NoPendingCast,
    FontListFailed,
    AccentColorFailed,
    PickerFailed,
    RendererRestartFailed,
    RendererStartFailed,
    ShortcutSuspendFailed,
    ShortcutResumeFailed,
    ShortcutUnavailable,
    SettingsSaveFailed,
    AutostartFailed,
    CacheInfoFailed,
    CacheClearFailed,
    ExportLogsFailed,
}

impl CommandErrorCode {
    /// 全部错误码，供契约测试遍历。
    #[cfg(test)]
    pub const ALL: &'static [Self] = &[
        Self::NotFound,
        Self::NotRunning,
        Self::IpcTimeout,
        Self::UnknownPlayer,
        Self::Unsupported,
        Self::UnsupportedPlatform,
        Self::Other,
        Self::Io,
        Self::Internal,
        Self::NoPendingCast,
        Self::FontListFailed,
        Self::AccentColorFailed,
        Self::PickerFailed,
        Self::RendererRestartFailed,
        Self::RendererStartFailed,
        Self::ShortcutSuspendFailed,
        Self::ShortcutResumeFailed,
        Self::ShortcutUnavailable,
        Self::SettingsSaveFailed,
        Self::AutostartFailed,
        Self::CacheInfoFailed,
        Self::CacheClearFailed,
        Self::ExportLogsFailed,
    ];

    /// 前端看到的 `code` 字符串。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::NotRunning => "not_running",
            Self::IpcTimeout => "ipc_timeout",
            Self::UnknownPlayer => "unknown_player",
            Self::Unsupported => "unsupported",
            Self::UnsupportedPlatform => "unsupported_platform",
            Self::Other => "other",
            Self::Io => "io",
            Self::Internal => "internal",
            Self::NoPendingCast => "no_pending_cast",
            Self::FontListFailed => "font_list_failed",
            Self::AccentColorFailed => "accent_color_failed",
            Self::PickerFailed => "picker_failed",
            Self::RendererRestartFailed => "renderer_restart_failed",
            Self::RendererStartFailed => "renderer_start_failed",
            Self::ShortcutSuspendFailed => "shortcut_suspend_failed",
            Self::ShortcutResumeFailed => "shortcut_resume_failed",
            Self::ShortcutUnavailable => "shortcut_unavailable",
            Self::SettingsSaveFailed => "settings_save_failed",
            Self::AutostartFailed => "autostart_failed",
            Self::CacheInfoFailed => "cache_info_failed",
            Self::CacheClearFailed => "cache_clear_failed",
            Self::ExportLogsFailed => "export_logs_failed",
        }
    }
}

/// Stable, machine-readable error returned by Tauri commands. The UI can map
/// `code` to localized copy and fall back to `message` for unexpected cases.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    pub fn new(code: CommandErrorCode, message: impl Into<String>) -> Self {
        Self {
            code: code.as_str(),
            message: message.into(),
        }
    }

    /// 兜底错误：运行时异常、线程池 join 失败这类没有更具体归类的情况。
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(CommandErrorCode::Internal, message)
    }
}

impl From<PlayerError> for CommandError {
    fn from(error: PlayerError) -> Self {
        let code = match &error {
            PlayerError::NotFound(_) => CommandErrorCode::NotFound,
            PlayerError::NotRunning => CommandErrorCode::NotRunning,
            PlayerError::IpcTimeout => CommandErrorCode::IpcTimeout,
            PlayerError::UnknownPlayer(_) => CommandErrorCode::UnknownPlayer,
            PlayerError::Unsupported(_) => CommandErrorCode::Unsupported,
            PlayerError::UnsupportedPlatform(_) => CommandErrorCode::UnsupportedPlatform,
            PlayerError::Other(_) => CommandErrorCode::Other,
            PlayerError::Io(_) => CommandErrorCode::Io,
        };
        Self::new(code, error.to_string())
    }
}

impl From<ConfigureError> for CommandError {
    fn from(error: ConfigureError) -> Self {
        let code = match &error {
            ConfigureError::Persist(_) => CommandErrorCode::SettingsSaveFailed,
            ConfigureError::Device(_) => CommandErrorCode::RendererStartFailed,
            ConfigureError::Shortcut(_) => CommandErrorCode::ShortcutUnavailable,
            ConfigureError::Autostart(_) => CommandErrorCode::AutostartFailed,
        };
        Self::new(code, error.to_string())
    }
}

impl From<String> for CommandError {
    fn from(message: String) -> Self {
        Self::internal(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 播放器域错误码的跨语言契约：前端 `PLAYER_ERROR_CODES` 是同一份清单。
    const CONTRACT: &str = include_str!("../../../src/contracts/player.ts");

    const PLAYER_CODES: &[CommandErrorCode] = &[
        CommandErrorCode::NotFound,
        CommandErrorCode::NotRunning,
        CommandErrorCode::IpcTimeout,
        CommandErrorCode::UnknownPlayer,
        CommandErrorCode::Unsupported,
        CommandErrorCode::UnsupportedPlatform,
        CommandErrorCode::Other,
        CommandErrorCode::Io,
    ];

    #[test]
    fn player_codes_match_frontend_contract() {
        for code in PLAYER_CODES {
            let code = code.as_str();
            assert!(
                CONTRACT.contains(&format!("'{code}'")),
                "player.ts is missing error code: {code}"
            );
        }
    }

    #[test]
    fn codes_are_unique_snake_case() {
        let mut seen = std::collections::HashSet::new();
        for code in CommandErrorCode::ALL {
            let code = code.as_str();
            assert!(
                code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "error code is not snake_case: {code}"
            );
            assert!(seen.insert(code), "duplicate error code: {code}");
        }
    }

    #[test]
    fn player_errors_keep_the_domain_codes() {
        let error = CommandError::from(PlayerError::NotFound("mpv".to_string()));
        assert_eq!(error.code, "not_found");
        assert!(error.message.contains("mpv"));

        let error = CommandError::from(PlayerError::IpcTimeout);
        assert_eq!(error.code, "ipc_timeout");
    }
}
