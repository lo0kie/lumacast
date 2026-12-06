use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, Serialize)]
#[serde(tag = "code", content = "message", rename_all = "snake_case")]
pub enum PlayerError {
    #[error("mpv not found: {0}")]
    NotFound(String),
    #[error("mpv is not running")]
    NotRunning,
    #[error("mpv IPC timed out")]
    IpcTimeout,
    #[error("unknown player: {0}")]
    UnknownPlayer(String),
    #[error("{0} 不支持该操作")]
    Unsupported(String),
    #[error("{0}")]
    UnsupportedPlatform(String),
    #[error("{0}")]
    Other(String),
    #[error("io error: {0}")]
    Io(String),
}

impl From<std::io::Error> for PlayerError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    const CONTRACT: &str = include_str!("../../src/contracts/player.ts");

    #[test]
    fn player_error_codes_match_frontend_contract() {
        for code in [
            "not_found",
            "not_running",
            "ipc_timeout",
            "unknown_player",
            "unsupported",
            "unsupported_platform",
            "other",
            "io",
        ] {
            assert!(
                CONTRACT.contains(code),
                "player.ts is missing error code: {code}"
            );
        }
    }
}
