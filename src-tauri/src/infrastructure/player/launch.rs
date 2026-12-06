use async_trait::async_trait;
use tokio::sync::Mutex;

use super::child::{lock_or_recover, spawn_player, ChildGuard};
use crate::application::ports::{MediaPlayer, PlayerSnapshot};
use crate::domain::TransportState;
use crate::error::PlayerError;
use crate::platform;

struct LaunchState {
    child: ChildGuard,
    uri: Option<String>,
    title: Option<String>,
    state: TransportState,
}

impl LaunchState {
    fn empty() -> Self {
        Self {
            child: ChildGuard::default(),
            uri: None,
            title: None,
            state: TransportState::NoMedia,
        }
    }
}

/// Launch-only adapter for players without a local control interface.
///
/// The cast is handed to the player as command-line arguments. Each argument
/// may contain `{uri}` or `{title}` placeholders; when no argument mentions
/// `{uri}` the URI is appended as the last argument. The renderer can report
/// that playback was started, but pause/seek/volume stay inside the player
/// window. Position is unknown, so the snapshot never fabricates one.
pub struct LaunchPlayer {
    path: String,
    args: Vec<String>,
    state: Mutex<LaunchState>,
}

impl LaunchPlayer {
    pub fn new(path: &str, args: Vec<String>) -> Self {
        Self {
            path: path.to_string(),
            args,
            state: Mutex::new(LaunchState::empty()),
        }
    }

    fn spawn(&self, uri: &str, title: Option<&str>) -> Result<ChildGuard, PlayerError> {
        let mut command_args = Vec::with_capacity(self.args.len() + 1);
        let mut has_uri = false;
        for arg in &self.args {
            if arg.contains("{uri}") {
                has_uri = true;
            }
            command_args.push(substitute(arg, uri, title));
        }
        if !has_uri {
            command_args.push(uri.to_string());
        }
        spawn_player(&self.path, command_args).map(ChildGuard::new)
    }

    fn unsupported(&self) -> PlayerError {
        PlayerError::Unsupported(format!("{}（不支持播放控制）", self.path))
    }
}

fn substitute(arg: &str, uri: &str, title: Option<&str>) -> String {
    arg.replace("{uri}", uri)
        .replace("{title}", title.unwrap_or(""))
}

#[async_trait]
impl MediaPlayer for LaunchPlayer {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        _start_secs: f64,
    ) -> Result<(), PlayerError> {
        platform::ensure_player_support()?;
        let mut state = lock_or_recover(&self.state).await;
        state.child.kill();
        *state = LaunchState::empty();

        let child = self.spawn(uri, title)?;
        *state = LaunchState {
            child,
            uri: Some(uri.to_string()),
            title: title.map(ToString::to_string),
            state: TransportState::Playing,
        };
        Ok(())
    }

    async fn play(&self) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn pause(&self) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn stop(&self) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.child.kill();
        state.state = TransportState::Stopped;
        Ok(())
    }

    async fn seek(&self, _position_secs: f64) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn set_volume(&self, _volume: u8) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn set_mute(&self, _muted: bool) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn set_speed(&self, _speed: f64) -> Result<(), PlayerError> {
        Err(self.unsupported())
    }

    async fn snapshot(&self) -> Option<PlayerSnapshot> {
        let mut state = lock_or_recover(&self.state).await;

        if state.state == TransportState::Playing && state.child.has_stopped() {
            state.child.forget();
            state.state = TransportState::Stopped;
        }

        if state.state == TransportState::NoMedia {
            return Some(PlayerSnapshot::default());
        }

        Some(PlayerSnapshot {
            state: state.state,
            uri: state.uri.clone(),
            title: state.title.clone(),
            duration_secs: None,
            // There is no control channel to ask this player for real
            // progress, so report zero rather than an elapsed-time guess.
            position_secs: 0.0,
            speed: 1.0,
            volume: crate::config::DEFAULT_VOLUME,
            muted: false,
        })
    }

    async fn available(&self) -> bool {
        platform::supports_internal_players() && platform::resolve_executable(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_placeholders_in_arguments() {
        assert_eq!(
            substitute("--input={uri}", "http://x/a.mp4", Some("Title")),
            "--input=http://x/a.mp4"
        );
        assert_eq!(substitute("{title}", "http://x", Some("Title")), "Title");
        assert_eq!(substitute("{title}", "http://x", None), "");
        assert_eq!(substitute("--flag", "http://x", None), "--flag");
    }
}
