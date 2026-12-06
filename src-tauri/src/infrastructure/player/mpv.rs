use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use interprocess::local_socket::{
    tokio::Stream as LocalSocketStream, ConnectOptions, GenericFilePath, ToFsName,
};
use interprocess::ConnectWaitMode;
use serde_json::{json, Value};
use tokio::io::{split, AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::sync::Mutex;
use uuid::Uuid;

use super::child::{
    deadline_in, lock_or_recover, player_command, read_line_with_timeout, spawn_mapped, ChildGuard,
    ReadOutcome,
};
use crate::application::ports::{MediaPlayer, PlayerSnapshot};
use crate::config;
use crate::domain::TransportState;
use crate::error::PlayerError;
use crate::platform;

/// mpv IPC command names and flags.
const IPC_SET_PROPERTY: &str = "set_property";
const IPC_GET_PROPERTY: &str = "get_property";
const IPC_LOADFILE: &str = "loadfile";
const IPC_SEEK: &str = "seek";
const IPC_STOP: &str = "stop";
const IPC_REPLACE: &str = "replace";
const IPC_ABSOLUTE: &str = "absolute";

/// mpv properties read and written over IPC.
const PROP_TITLE: &str = "title";
const PROP_PAUSE: &str = "pause";
const PROP_VOLUME: &str = "volume";
const PROP_MUTE: &str = "mute";
const PROP_SPEED: &str = "speed";
const PROP_IDLE_ACTIVE: &str = "idle-active";
const PROP_PATH: &str = "path";
const PROP_STREAM_OPEN_FILENAME: &str = "stream-open-filename";
const PROP_MEDIA_TITLE: &str = "media-title";
const PROP_DURATION: &str = "duration";
const PROP_TIME_POS: &str = "time-pos";

/// JSON keys in mpv IPC envelopes.
const KEY_COMMAND: &str = "command";
const KEY_REQUEST_ID: &str = "request_id";
const KEY_DATA: &str = "data";
const KEY_ERROR: &str = "error";
const KEY_SUCCESS: &str = "success";
const PROP_EOF_REACHED: &str = "eof-reached";

/// Startup arguments shared by all mpv modes and the bundled-window extras.
const BASE_ARGS: [&str; 4] = [
    "--idle=yes",
    "--no-terminal",
    "--force-window=yes",
    "--keep-open=yes",
];
const BUNDLED_ARGS: [&str; 5] = [
    "--no-border",
    "--no-window-dragging",
    "--show-in-taskbar=no",
    "--autofit=80%x80%",
    "--osc=yes",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MpvWindowMode {
    External,
    Builtin,
}

struct MpvConnection {
    reader: BufReader<ReadHalf<LocalSocketStream>>,
    writer: WriteHalf<LocalSocketStream>,
}

impl MpvConnection {
    async fn send(&mut self, value: &Value) -> Result<(), PlayerError> {
        let line =
            serde_json::to_string(value).map_err(|error| PlayerError::Other(error.to_string()))?;
        self.writer.write_all(line.as_bytes()).await?;
        self.writer.write_all(b"\n").await?;
        self.writer.flush().await?;
        Ok(())
    }

    async fn read_response(&mut self, request_id: u64) -> Result<Value, PlayerError> {
        let deadline = deadline_in(config::MPV_COMMAND_TIMEOUT_SECS);

        loop {
            let mut line = String::new();
            let outcome = read_line_with_timeout(deadline, async {
                let read = self.reader.read_line(&mut line).await?;
                Ok((read > 0).then_some(line))
            })
            .await?;

            let line = match outcome {
                ReadOutcome::Line(line) => line,
                ReadOutcome::Closed => return Err(PlayerError::not_running()),
                ReadOutcome::Timeout => return Err(PlayerError::ipc_timeout()),
            };

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let value: Value = serde_json::from_str(trimmed)
                .map_err(|error| PlayerError::Other(error.to_string()))?;

            if value.get(KEY_REQUEST_ID).and_then(Value::as_u64) == Some(request_id) {
                return Ok(value);
            }
        }
    }
}

async fn connect(path: &Path) -> Result<MpvConnection, PlayerError> {
    let name = path.to_fs_name::<GenericFilePath>()?;
    let stream = ConnectOptions::new()
        .name(name)
        .wait_mode(ConnectWaitMode::Timeout(Duration::ZERO))
        .connect_tokio()
        .await?;
    let (reader, writer) = split(stream);
    Ok(MpvConnection {
        reader: BufReader::new(reader),
        writer,
    })
}

struct MpvState {
    child: ChildGuard,
    connection: Option<MpvConnection>,
}

impl MpvState {
    fn new() -> Self {
        Self {
            child: ChildGuard::default(),
            connection: None,
        }
    }
}

pub struct MpvPlayer {
    path: Option<String>,
    window_mode: MpvWindowMode,
    extra_args: Vec<String>,
    ipc_path: PathBuf,
    state: Mutex<MpvState>,
    /// Serializes IPC round-trips. The state lock is only held while taking
    /// or restoring the connection, never across a network read.
    io: Mutex<()>,
    request_id: AtomicU64,
}

impl MpvPlayer {
    /// `bundled` selects the window mode: the payload shipped with the full
    /// edition opens borderless, while a user-installed mpv keeps its chrome.
    pub fn new(path: &str, bundled: bool, extra_args: Vec<String>) -> Self {
        let ipc_id = Uuid::new_v4().simple();
        let ipc_path = platform::player_ipc_endpoint(&ipc_id.to_string());
        let path = (!path.trim().is_empty()).then(|| path.to_string());

        Self {
            path,
            window_mode: if bundled {
                MpvWindowMode::Builtin
            } else {
                MpvWindowMode::External
            },
            extra_args,
            ipc_path,
            state: Mutex::new(MpvState::new()),
            io: Mutex::new(()),
            request_id: AtomicU64::new(1),
        }
    }

    async fn ensure_started(&self) -> Result<(), PlayerError> {
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| PlayerError::Other("未配置 MPV 可执行文件".to_string()))?;
        let mut state = lock_or_recover(&self.state).await;
        state.child.reap_exited();
        // 进程退出后 IPC 句柄可能还留在手里，直到下一次写入才暴露。
        // 先把它丢掉：关闭 mpv 窗口后的下一次投屏应当直接拉起新进程，
        // 而不是先失败一次。
        if state.child.is_none() {
            state.connection = None;
        }
        if state.connection.is_some() {
            return Ok(());
        }

        if state.child.is_none() {
            tracing::debug!("starting mpv: {path}");
            let mut command = player_command(path);
            command
                .args(BASE_ARGS)
                .arg(format!("--input-ipc-server={}", self.ipc_path.display()))
                .arg(format!("--volume={}", config::DEFAULT_VOLUME))
                .arg(format!("--title={}", config::APP_NAME))
                .args(&self.extra_args);
            if self.window_mode == MpvWindowMode::Builtin {
                command.args(BUNDLED_ARGS);
            }

            let child = spawn_mapped(command, path)?;
            state.child.adopt(child);
            tracing::debug!("mpv process started: pid={:?}", state.child.pid());
        }

        for _ in 0..config::MPV_START_ATTEMPTS {
            match connect(&self.ipc_path).await {
                Ok(connection) => {
                    state.connection = Some(connection);
                    tracing::debug!("mpv IPC connected: {}", self.ipc_path.display());
                    return Ok(());
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(config::MPV_CONNECT_INTERVAL_MS))
                        .await;
                }
            }
        }

        state.child.kill();
        tracing::warn!("mpv IPC did not become ready: {path}");
        Err(PlayerError::ipc_timeout())
    }

    /// Runs a command, starting mpv when needed. Use only for explicit user or
    /// controller actions, never for passive polling.
    async fn command(&self, command: Vec<Value>) -> Result<Value, PlayerError> {
        self.run_command(command, true).await
    }

    /// Runs a command only when an IPC connection already exists. A closed
    /// mpv must not be restarted by the status monitor.
    async fn command_if_running(&self, command: Vec<Value>) -> Result<Value, PlayerError> {
        self.run_command(command, false).await
    }

    async fn run_command(
        &self,
        command: Vec<Value>,
        start_if_needed: bool,
    ) -> Result<Value, PlayerError> {
        let _io = lock_or_recover(&self.io).await;
        if start_if_needed {
            self.ensure_started().await?;
        } else if lock_or_recover(&self.state).await.connection.is_none() {
            return Err(PlayerError::not_running());
        }

        let request_id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let mut connection = {
            let mut state = lock_or_recover(&self.state).await;
            state
                .connection
                .take()
                .ok_or_else(PlayerError::not_running)?
        };

        if let Err(error) = connection
            .send(&json!({ KEY_COMMAND: command, KEY_REQUEST_ID: request_id }))
            .await
        {
            tracing::debug!("mpv IPC send failed: {error}");
            let mut state = lock_or_recover(&self.state).await;
            state.child.reap_exited();
            state.connection = Some(connection);
            return Err(error);
        }

        let response = match connection.read_response(request_id).await {
            Ok(response) => response,
            Err(error) => {
                tracing::debug!("mpv IPC read failed: {error}");
                let mut state = lock_or_recover(&self.state).await;
                state.child.reap_exited();
                state.connection = Some(connection);
                return Err(error);
            }
        };

        lock_or_recover(&self.state).await.connection = Some(connection);

        if let Some(error) = response.get(KEY_ERROR).and_then(Value::as_str) {
            if error != KEY_SUCCESS {
                return Err(PlayerError::Other(error.to_string()));
            }
        }

        Ok(response)
    }

    async fn set_property(&self, name: &str, value: Value) -> Result<(), PlayerError> {
        self.command_if_running(vec![json!(IPC_SET_PROPERTY), json!(name), value])
            .await?;
        Ok(())
    }

    async fn property(&self, name: &str) -> Option<Value> {
        self.command_if_running(vec![json!(IPC_GET_PROPERTY), json!(name)])
            .await
            .ok()?
            .get(KEY_DATA)
            .cloned()
            .filter(|value| !value.is_null())
    }

    async fn bool_property(&self, name: &str, default: bool) -> bool {
        self.property(name)
            .await
            .and_then(|value| value.as_bool())
            .unwrap_or(default)
    }

    async fn string_property(&self, name: &str) -> Option<String> {
        self.property(name)
            .await
            .and_then(|value| value.as_str().map(ToString::to_string))
    }

    async fn number_property(&self, name: &str) -> Option<f64> {
        self.property(name).await.and_then(|value| value.as_f64())
    }
}

#[async_trait]
impl MediaPlayer for MpvPlayer {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        start_secs: f64,
    ) -> Result<(), PlayerError> {
        platform::ensure_player_support()?;
        self.command(vec![json!(IPC_LOADFILE), json!(uri), json!(IPC_REPLACE)])
            .await?;

        if let Some(title) = title {
            let _ = self.set_property(PROP_TITLE, json!(title)).await;
        }

        if start_secs > 0.0 {
            self.command(vec![
                json!(IPC_SEEK),
                json!(start_secs),
                json!(IPC_ABSOLUTE),
            ])
            .await?;
        }

        let _ = self.set_property(PROP_PAUSE, json!(false)).await;
        Ok(())
    }

    async fn play(&self) -> Result<(), PlayerError> {
        self.set_property(PROP_PAUSE, json!(false)).await
    }

    async fn pause(&self) -> Result<(), PlayerError> {
        self.set_property(PROP_PAUSE, json!(true)).await
    }

    async fn stop(&self) -> Result<(), PlayerError> {
        self.command(vec![json!(IPC_STOP)]).await?;
        Ok(())
    }

    async fn seek(&self, position_secs: f64) -> Result<(), PlayerError> {
        self.command(vec![
            json!(IPC_SEEK),
            json!(position_secs.max(0.0)),
            json!(IPC_ABSOLUTE),
        ])
        .await?;
        Ok(())
    }

    async fn set_volume(&self, volume: u8) -> Result<(), PlayerError> {
        self.set_property(PROP_VOLUME, json!(volume.min(config::MAX_VOLUME)))
            .await
    }

    async fn set_mute(&self, muted: bool) -> Result<(), PlayerError> {
        self.set_property(PROP_MUTE, json!(muted)).await
    }

    async fn set_speed(&self, speed: f64) -> Result<(), PlayerError> {
        self.set_property(
            PROP_SPEED,
            json!(speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED)),
        )
        .await
    }

    async fn snapshot(&self) -> Option<PlayerSnapshot> {
        // Do not inspect `connection` without the IO lock: `run_command`
        // temporarily takes the connection out while it waits for a response,
        // and a simultaneous poll would otherwise report NoMedia.
        let idle = self
            .property(PROP_IDLE_ACTIVE)
            .await?
            .as_bool()
            .unwrap_or(true);
        let eof = self
            .property(PROP_EOF_REACHED)
            .await
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let pause = self.property(PROP_PAUSE).await?.as_bool().unwrap_or(false);

        let state = if eof {
            TransportState::Stopped
        } else if idle {
            TransportState::NoMedia
        } else if pause {
            TransportState::Paused
        } else {
            TransportState::Playing
        };

        let mut uri = self.string_property(PROP_PATH).await;
        if uri.is_none() {
            // Some network streams report only stream-open-filename.
            uri = self.string_property(PROP_STREAM_OPEN_FILENAME).await;
        }
        let title = self.string_property(PROP_MEDIA_TITLE).await;
        let duration_secs = self.number_property(PROP_DURATION).await;
        let position_secs = self.number_property(PROP_TIME_POS).await.unwrap_or(0.0);
        let volume = self
            .number_property(PROP_VOLUME)
            .await
            .unwrap_or(f64::from(config::DEFAULT_VOLUME))
            .round()
            .clamp(0.0, f64::from(config::MAX_VOLUME)) as u8;
        let muted = self.bool_property(PROP_MUTE, false).await;
        let speed = self.number_property(PROP_SPEED).await.unwrap_or(1.0);

        Some(PlayerSnapshot {
            state,
            uri,
            title,
            duration_secs,
            position_secs: position_secs.max(0.0),
            speed,
            volume,
            muted,
        })
    }

    async fn available(&self) -> bool {
        if !platform::supports_internal_players() {
            return false;
        }
        let Some(path) = self.path.as_deref() else {
            return false;
        };
        if !platform::resolve_executable(path) {
            return false;
        }
        let mut command = player_command(path);
        command.arg("--version");
        command
            .status()
            .await
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_ipc_endpoint_fails_without_waiting() {
        let id = Uuid::new_v4().simple();
        let path = if cfg!(windows) {
            PathBuf::from(format!(r"\\.\pipe\lumacast-missing-{id}"))
        } else {
            std::env::temp_dir().join(format!("lumacast-missing-{id}.sock"))
        };

        let started = tokio::time::Instant::now();
        assert!(connect(&path).await.is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn passive_commands_never_start_the_player() {
        let player = MpvPlayer::new("lumacast-missing-player", false, Vec::new());

        let result = player
            .command_if_running(vec![json!("get_property"), json!("idle-active")])
            .await;
        assert!(matches!(result, Err(PlayerError::NotRunning)));

        assert!(player.snapshot().await.is_none());
    }
}
