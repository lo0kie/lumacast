use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::sync::Mutex;
use tokio::time::Instant;

use super::child::{
    deadline_in, lock_or_recover, read_line_with_timeout, spawn_mapped, ChildGuard, ReadOutcome,
};
use crate::application::ports::{MediaPlayer, PlayerSnapshot};
use crate::config;
use crate::domain::TransportState;
use crate::error::PlayerError;
use crate::platform;

/// Wire-format literals for the plugin player protocol. They mirror
/// `src/contracts/plugin.ts` and `docs/PLUGINS.md`; the tests at the bottom of
/// this module assert that all three stay in sync.
const CMD_LOAD: &str = "load";
const CMD_PLAY: &str = "play";
const CMD_PAUSE: &str = "pause";
const CMD_STOP: &str = "stop";
const CMD_SEEK: &str = "seek";
const CMD_VOLUME: &str = "volume";
const CMD_MUTE: &str = "mute";
const CMD_SPEED: &str = "speed";
const CMD_SNAPSHOT: &str = "snapshot";

const FIELD_COMMAND: &str = "command";
const FIELD_ID: &str = "id";
const FIELD_OK: &str = "ok";
const FIELD_ERROR: &str = "error";
const FIELD_SNAPSHOT: &str = "snapshot";
const FIELD_STATE: &str = "state";
const FIELD_URI: &str = "uri";
const FIELD_TITLE: &str = "title";
const FIELD_START_SECS: &str = "startSecs";
const FIELD_DURATION_SECS: &str = "durationSecs";
const FIELD_POSITION_SECS: &str = "positionSecs";
const FIELD_SPEED: &str = "speed";
const FIELD_VOLUME: &str = "volume";
const FIELD_MUTED: &str = "muted";

const STATE_PLAYING: &str = "playing";
const STATE_PAUSED: &str = "paused";
const STATE_STOPPED: &str = "stopped";

#[derive(Default)]
struct PluginState {
    child: ChildGuard,
    stdin: Option<ChildStdin>,
    stdout: Option<Lines<BufReader<ChildStdout>>>,
    pending: VecDeque<Value>,
    snapshot: PlayerSnapshot,
}

impl PluginState {
    /// Drops the process handles. The guard keeps the process itself; this only
    /// forgets the pipes so the next request restarts the plugin.
    fn forget(&mut self) {
        self.child.forget();
        self.stdin = None;
        self.stdout = None;
    }
}

/// Adapter for a long-lived plugin process that implements the player
/// protocol.
///
/// Unlike the short-lived event plugins, this process stays alive for the
/// whole session and speaks newline-delimited JSON over stdin/stdout. Every
/// request carries an `id` and is answered by a line with the same `id`:
///
/// ```text
/// -> {"id":1,"command":"load","uri":"http://…","title":"…","startSecs":0}
/// <- {"id":1,"ok":true,"snapshot":{"state":"playing",…}}
/// ```
///
/// The plugin may also push `{"event":"state","snapshot":{…}}` lines at any
/// time; they are consumed while waiting for a response.
pub struct PluginPlayerProcess {
    entry: PathBuf,
    args: Vec<String>,
    /// Optional controls declared by the manifest. `load`/`play`/`stop` are
    /// always sent; anything not listed here is a local no-op.
    capabilities: Vec<String>,
    state: Mutex<PluginState>,
    request_id: AtomicU64,
}

impl PluginPlayerProcess {
    pub fn new(entry: &Path, args: Vec<String>, capabilities: Vec<String>) -> Self {
        Self {
            entry: entry.to_path_buf(),
            args,
            capabilities,
            state: Mutex::new(PluginState::default()),
            request_id: AtomicU64::new(1),
        }
    }

    fn supports(&self, capability: &str) -> bool {
        crate::domain::supports_capability(&self.capabilities, capability)
    }

    fn capability(&self, capability: &str) -> &'static str {
        match capability {
            "pause" => CMD_PAUSE,
            "seek" => CMD_SEEK,
            "volume" => CMD_VOLUME,
            "mute" => CMD_MUTE,
            "speed" => CMD_SPEED,
            _ => CMD_SNAPSHOT,
        }
    }

    /// Unsupported optional controls succeed as no-ops: the app's own session
    /// state still moves, while the player simply is not asked to follow.
    fn skip(&self, capability: &str) -> Result<(), PlayerError> {
        if self.supports(capability) {
            return Ok(());
        }
        tracing::debug!(
            "plugin player does not support {} ({})",
            capability,
            self.capability(capability)
        );
        Ok(())
    }

    async fn ensure_started(
        state: &mut PluginState,
        entry: &Path,
        args: &[String],
    ) -> Result<(), PlayerError> {
        if state.child.is_running() {
            return Ok(());
        }

        state.forget();

        if !entry.is_file() {
            return Err(PlayerError::not_found(entry));
        }

        let mut command = platform::plugin_command(entry);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(directory) = entry.parent() {
            command.current_dir(directory);
        }

        let mut child = spawn_mapped(command, entry)?;

        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .map(|stdout| BufReader::new(stdout).lines());
        state.child.adopt(child);
        state.stdin = stdin;
        state.stdout = stdout;
        state.pending.clear();
        tracing::debug!("plugin player started: {}", entry.display());
        Ok(())
    }

    /// Sends one request and waits for the response with the matching id,
    /// returning it without turning `ok:false` into an error.
    async fn exchange(&self, command: Value) -> Result<Value, PlayerError> {
        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let mut state = lock_or_recover(&self.state).await;
        Self::ensure_started(&mut state, &self.entry, &self.args).await?;

        Self::write_request(&mut state, command, id).await?;
        Self::await_response(&mut state, id).await
    }

    async fn exchange_if_running(&self, command: Value) -> Result<Value, PlayerError> {
        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        let mut state = lock_or_recover(&self.state).await;
        if state.child.has_stopped() {
            state.forget();
            return Err(PlayerError::not_running());
        }
        Self::write_request(&mut state, command, id).await?;
        Self::await_response(&mut state, id).await
    }

    /// Serializes one request as a JSON line and writes it to the plugin.
    async fn write_request(
        state: &mut PluginState,
        command: Value,
        id: u64,
    ) -> Result<(), PlayerError> {
        let line = {
            let mut payload = command;
            if let Value::Object(map) = &mut payload {
                map.insert(FIELD_ID.to_string(), json!(id));
            }
            serde_json::to_string(&payload)
                .map_err(|error| PlayerError::Other(error.to_string()))?
        };

        let Some(stdin) = state.stdin.as_mut() else {
            return Err(PlayerError::not_running());
        };
        if let Err(error) = async {
            stdin.write_all(line.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await
        }
        .await
        {
            tracing::debug!("plugin player write failed: {error}");
            state.forget();
            return Err(PlayerError::Io(error.to_string()));
        }
        Ok(())
    }

    /// Reads lines until the response with `id` arrives, buffering (and
    /// capping) out-of-order responses and absorbing pushed events.
    async fn await_response(state: &mut PluginState, id: u64) -> Result<Value, PlayerError> {
        let deadline = deadline_in(config::PLUGIN_PLAYER_TIMEOUT_SECS);
        loop {
            if let Some(index) = state
                .pending
                .iter()
                .position(|value| value.get(FIELD_ID).and_then(Value::as_u64) == Some(id))
            {
                let response = state.pending.remove(index).unwrap_or(Value::Null);
                Self::absorb_event(state, &response);
                return Ok(response);
            }

            let Some(raw) = Self::next_line(state, deadline).await? else {
                state.forget();
                return Err(PlayerError::not_running());
            };
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
                tracing::debug!("plugin player emitted non-JSON output: {trimmed}");
                continue;
            };
            if value.get(FIELD_ID).is_some() {
                // 只保留最新的若干条响应；异常插件持续推送带 id 的输出时，
                // 队列不能无限增长。
                if state.pending.len() >= config::PLUGIN_MAX_PENDING {
                    state.pending.pop_front();
                }
                state.pending.push_back(value);
            } else {
                Self::absorb_event(state, &value);
            }
        }
    }

    /// Reads one line from the plugin. `None` means end of stream.
    async fn next_line(
        state: &mut PluginState,
        deadline: Instant,
    ) -> Result<Option<String>, PlayerError> {
        let Some(stdout) = state.stdout.as_mut() else {
            return Err(PlayerError::not_running());
        };
        match read_line_with_timeout(deadline, stdout.next_line()).await? {
            ReadOutcome::Line(line) => Ok(Some(line)),
            ReadOutcome::Closed => Ok(None),
            ReadOutcome::Timeout => Err(PlayerError::ipc_timeout()),
        }
    }

    fn absorb_event(state: &mut PluginState, value: &Value) {
        if let Some(Value::Object(fields)) = value.get(FIELD_SNAPSHOT) {
            apply_snapshot_patch(&mut state.snapshot, fields);
        }
    }

    /// Sends one request and fails when the plugin answers `ok:false`.
    async fn request(&self, command: Value) -> Result<Value, PlayerError> {
        Self::interpret(&self.exchange(command).await?)
    }

    fn interpret(response: &Value) -> Result<Value, PlayerError> {
        if response.get(FIELD_OK).and_then(Value::as_bool) == Some(false) {
            let message = response
                .get(FIELD_ERROR)
                .and_then(Value::as_str)
                .unwrap_or("插件播放器返回失败");
            return Err(PlayerError::Other(message.to_string()));
        }
        Ok(response.clone())
    }

    /// Minimal handshake used by the plugin test button: start the process and
    /// ask for a snapshot. Any well-formed response with the matching id
    /// proves the protocol loop works; `ok:false` is reported as a response,
    /// not as a handshake failure.
    pub async fn handshake(&self) -> Result<Value, PlayerError> {
        self.exchange(json!({ FIELD_COMMAND: CMD_SNAPSHOT })).await
    }
}

#[async_trait]
impl MediaPlayer for PluginPlayerProcess {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        start_secs: f64,
    ) -> Result<(), PlayerError> {
        platform::ensure_player_support()?;
        self.request(json!({
            FIELD_COMMAND: CMD_LOAD,
            FIELD_URI: uri,
            FIELD_TITLE: title,
            FIELD_START_SECS: start_secs.max(0.0),
        }))
        .await?;
        Ok(())
    }

    async fn play(&self) -> Result<(), PlayerError> {
        self.request(json!({ FIELD_COMMAND: CMD_PLAY })).await?;
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlayerError> {
        if !self.supports("pause") {
            return self.skip("pause");
        }
        self.request(json!({ FIELD_COMMAND: CMD_PAUSE })).await?;
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlayerError> {
        self.request(json!({ FIELD_COMMAND: CMD_STOP })).await?;
        Ok(())
    }

    async fn seek(&self, position_secs: f64) -> Result<(), PlayerError> {
        if !self.supports("seek") {
            return self.skip("seek");
        }
        self.request(
            json!({ FIELD_COMMAND: CMD_SEEK, FIELD_POSITION_SECS: position_secs.max(0.0) }),
        )
        .await?;
        Ok(())
    }

    async fn set_volume(&self, volume: u8) -> Result<(), PlayerError> {
        if !self.supports("volume") {
            return self.skip("volume");
        }
        self.request(
            json!({ FIELD_COMMAND: CMD_VOLUME, FIELD_VOLUME: volume.min(config::MAX_VOLUME) }),
        )
        .await?;
        Ok(())
    }

    async fn set_mute(&self, muted: bool) -> Result<(), PlayerError> {
        if !self.supports("mute") {
            return self.skip("mute");
        }
        self.request(json!({ FIELD_COMMAND: CMD_MUTE, FIELD_MUTED: muted }))
            .await?;
        Ok(())
    }

    async fn set_speed(&self, speed: f64) -> Result<(), PlayerError> {
        if !self.supports("speed") {
            return self.skip("speed");
        }
        let speed = speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED);
        self.request(json!({ FIELD_COMMAND: CMD_SPEED, FIELD_SPEED: speed }))
            .await?;
        Ok(())
    }

    async fn snapshot(&self) -> Option<PlayerSnapshot> {
        let state = lock_or_recover(&self.state).await;
        if state.child.is_none() {
            return None;
        }
        let cached = state.snapshot.clone();
        drop(state);

        if !self.supports("snapshot") {
            return Some(cached);
        }

        // Polling must never restart a process that exited, and a slow plugin
        // should not stall the status monitor, so only ask a live process and
        // fall back to the last known state on any error.
        match tokio::time::timeout(
            Duration::from_secs(config::PLUGIN_PLAYER_TIMEOUT_SECS),
            self.exchange_if_running(json!({ FIELD_COMMAND: CMD_SNAPSHOT })),
        )
        .await
        {
            Ok(Ok(_)) => {
                let state = lock_or_recover(&self.state).await;
                Some(state.snapshot.clone())
            }
            _ => Some(cached),
        }
    }

    async fn available(&self) -> bool {
        platform::supports_internal_players() && self.entry.is_file()
    }
}

#[cfg(test)]
fn snapshot_from_json(value: &Value) -> Option<PlayerSnapshot> {
    let state = match value.get(FIELD_STATE).and_then(Value::as_str)? {
        STATE_PLAYING => TransportState::Playing,
        STATE_PAUSED => TransportState::Paused,
        STATE_STOPPED => TransportState::Stopped,
        _ => TransportState::NoMedia,
    };
    Some(PlayerSnapshot {
        state,
        uri: value
            .get(FIELD_URI)
            .and_then(Value::as_str)
            .map(ToString::to_string),
        title: value
            .get(FIELD_TITLE)
            .and_then(Value::as_str)
            .map(ToString::to_string),
        duration_secs: value
            .get(FIELD_DURATION_SECS)
            .and_then(Value::as_f64)
            .filter(|value| *value > 0.0),
        position_secs: value
            .get(FIELD_POSITION_SECS)
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .max(0.0),
        speed: value
            .get(FIELD_SPEED)
            .and_then(Value::as_f64)
            .unwrap_or(1.0),
        volume: value
            .get(FIELD_VOLUME)
            .and_then(Value::as_u64)
            .map_or(config::DEFAULT_VOLUME, |value| {
                value.min(u64::from(config::MAX_VOLUME)) as u8
            }),
        muted: value
            .get(FIELD_MUTED)
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn apply_snapshot_patch(snapshot: &mut PlayerSnapshot, fields: &serde_json::Map<String, Value>) {
    if let Some(state) = fields.get(FIELD_STATE).and_then(Value::as_str) {
        snapshot.state = match state {
            STATE_PLAYING => TransportState::Playing,
            STATE_PAUSED => TransportState::Paused,
            STATE_STOPPED => TransportState::Stopped,
            _ => TransportState::NoMedia,
        };
    }
    if let Some(uri) = fields.get(FIELD_URI) {
        snapshot.uri = uri.as_str().map(ToString::to_string);
    }
    if let Some(title) = fields.get(FIELD_TITLE) {
        snapshot.title = title.as_str().map(ToString::to_string);
    }
    if let Some(duration) = fields
        .get(FIELD_DURATION_SECS)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value >= 0.0)
    {
        snapshot.duration_secs = Some(duration);
    }
    if let Some(position) = fields
        .get(FIELD_POSITION_SECS)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
    {
        snapshot.position_secs = position.max(0.0);
    }
    if let Some(speed) = fields
        .get(FIELD_SPEED)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
    {
        snapshot.speed = speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED);
    }
    if let Some(volume) = fields.get(FIELD_VOLUME).and_then(Value::as_u64) {
        snapshot.volume = volume.min(u64::from(config::MAX_VOLUME)) as u8;
    }
    if let Some(muted) = fields.get(FIELD_MUTED).and_then(Value::as_bool) {
        snapshot.muted = muted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_snapshot() {
        let snapshot = snapshot_from_json(&json!({
            FIELD_STATE: STATE_PLAYING,
            FIELD_URI: "http://example.com/a.mp4",
            FIELD_POSITION_SECS: 12.5,
        }))
        .unwrap();
        assert_eq!(snapshot.state, TransportState::Playing);
        assert_eq!(snapshot.uri.as_deref(), Some("http://example.com/a.mp4"));
        assert_eq!(snapshot.position_secs, 12.5);
    }

    #[test]
    fn applies_partial_snapshot_patch() {
        let mut snapshot = PlayerSnapshot {
            state: TransportState::Playing,
            uri: Some("http://example.com/a.mp4".to_string()),
            title: Some("A".to_string()),
            duration_secs: Some(120.0),
            position_secs: 30.0,
            speed: 1.5,
            volume: 42,
            muted: false,
        };
        let mut fields = serde_json::Map::new();
        fields.insert(FIELD_STATE.to_string(), json!(STATE_PAUSED));
        fields.insert(FIELD_POSITION_SECS.to_string(), json!(42.0));
        apply_snapshot_patch(&mut snapshot, &fields);

        assert_eq!(snapshot.state, TransportState::Paused);
        assert_eq!(snapshot.position_secs, 42.0);
        assert_eq!(snapshot.uri.as_deref(), Some("http://example.com/a.mp4"));
        assert_eq!(snapshot.title.as_deref(), Some("A"));
        assert_eq!(snapshot.volume, 42);
    }

    /// Single-source checks: the wire literals above must appear in both the
    /// TypeScript contract and the protocol documentation.
    const CONTRACT: &str = include_str!("../../../../src/contracts/plugin.ts");
    const DOCS: &str = include_str!("../../../../docs/PLUGINS.md");

    #[test]
    fn commands_match_contract_and_docs() {
        for command in [
            CMD_LOAD,
            CMD_PLAY,
            CMD_PAUSE,
            CMD_STOP,
            CMD_SEEK,
            CMD_VOLUME,
            CMD_MUTE,
            CMD_SPEED,
            CMD_SNAPSHOT,
        ] {
            assert!(
                CONTRACT.contains(command),
                "command {command} missing from plugin.ts"
            );
            assert!(
                DOCS.contains(command),
                "command {command} missing from docs/PLUGINS.md"
            );
        }
    }

    #[test]
    fn fields_match_contract_and_docs() {
        for field in [
            FIELD_COMMAND,
            FIELD_ID,
            FIELD_OK,
            FIELD_ERROR,
            FIELD_SNAPSHOT,
            FIELD_STATE,
            FIELD_START_SECS,
            FIELD_URI,
            FIELD_TITLE,
            FIELD_DURATION_SECS,
            FIELD_POSITION_SECS,
            FIELD_SPEED,
            FIELD_VOLUME,
            FIELD_MUTED,
        ] {
            assert!(
                CONTRACT.contains(field),
                "field {field} missing from plugin.ts"
            );
            assert!(
                DOCS.contains(field),
                "field {field} missing from docs/PLUGINS.md"
            );
        }
    }

    #[test]
    fn playback_states_match_contract_and_docs() {
        for state in [STATE_PLAYING, STATE_PAUSED, STATE_STOPPED] {
            assert!(
                CONTRACT.contains(state),
                "state {state} missing from plugin.ts"
            );
            assert!(
                DOCS.contains(state),
                "state {state} missing from docs/PLUGINS.md"
            );
        }
    }

    #[test]
    fn parses_plugin_snapshots() {
        let snapshot = snapshot_from_json(&json!({
            "state": "playing",
            "uri": "http://example.com/a.mp4",
            "title": "Demo",
            "durationSecs": 120.0,
            "positionSecs": 5.5,
            "speed": 1.25,
            "volume": 40,
            "muted": true
        }))
        .unwrap();
        assert_eq!(snapshot.state, TransportState::Playing);
        assert_eq!(snapshot.title.as_deref(), Some("Demo"));
        assert_eq!(snapshot.duration_secs, Some(120.0));
        assert_eq!(snapshot.position_secs, 5.5);
        assert!(snapshot.muted);
    }

    #[tokio::test]
    async fn a_missing_entry_fails_without_a_process() {
        let player = PluginPlayerProcess::new(
            Path::new("lumacast-missing-plugin"),
            Vec::new(),
            crate::domain::default_capabilities(),
        );
        let result = player.play().await;
        assert!(matches!(result, Err(PlayerError::NotFound(_))));
        assert!(player.snapshot().await.is_none());
    }

    #[tokio::test]
    async fn unsupported_optional_controls_are_local_noops() {
        // A manifest that declares only snapshot support: pause/seek/volume/
        // mute/speed must not start the (missing) process at all.
        let player = PluginPlayerProcess::new(
            Path::new("lumacast-missing-plugin"),
            Vec::new(),
            vec!["snapshot".to_string()],
        );
        player.pause().await.unwrap();
        player.seek(10.0).await.unwrap();
        player.set_volume(20).await.unwrap();
        player.set_mute(true).await.unwrap();
        player.set_speed(2.0).await.unwrap();
        assert!(player.snapshot().await.is_none());
    }
}
