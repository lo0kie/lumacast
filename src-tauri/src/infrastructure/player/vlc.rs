use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde_json::Value;
use tokio::sync::Mutex;
use url::Url;
use uuid::Uuid;

use super::child::{lock_or_recover, player_command, spawn_mapped, ChildGuard};
use crate::application::ports::{MediaPlayer, PlayerSnapshot};
use crate::config;
use crate::domain::TransportState;
use crate::error::PlayerError;
use crate::platform;

const VLC_VOLUME_MAX: f64 = 256.0;

struct VlcState {
    child: ChildGuard,
    port: Option<u16>,
    password: String,
    uri: Option<String>,
    title: Option<String>,
    state: TransportState,
    position_secs: f64,
    duration_secs: Option<f64>,
    volume: u8,
    muted: bool,
    speed: f64,
}

impl Default for VlcState {
    fn default() -> Self {
        Self {
            child: ChildGuard::default(),
            port: None,
            password: String::new(),
            uri: None,
            title: None,
            state: TransportState::NoMedia,
            position_secs: 0.0,
            duration_secs: None,
            volume: config::DEFAULT_VOLUME,
            muted: false,
            speed: 1.0,
        }
    }
}

/// VLC adapter using the built-in HTTP interface.
///
/// VLC is started without media ("idle"), then casts are loaded through
/// `in_play`. This keeps one VLC window and one control port for the whole
/// session, mirroring the mpv adapter.
pub struct VlcPlayer {
    path: String,
    extra_args: Vec<String>,
    http: Client,
    state: Mutex<VlcState>,
    /// Serializes process startup so two concurrent loads cannot both pass
    /// the "not running" check and spawn a second VLC.
    start: Mutex<()>,
}

impl VlcPlayer {
    pub fn new(path: &str, extra_args: Vec<String>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(config::VLC_HTTP_TIMEOUT_SECS))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            path: path.to_string(),
            extra_args,
            http,
            state: Mutex::new(VlcState::default()),
            start: Mutex::new(()),
        }
    }

    /// Returns the live control endpoint, clearing a process that exited.
    async fn connection(&self) -> Option<(u16, String)> {
        let mut state = lock_or_recover(&self.state).await;
        if state.child.has_stopped() {
            state.child.forget();
            state.port = None;
            if state.state != TransportState::NoMedia {
                state.state = TransportState::Stopped;
            }
            state.position_secs = 0.0;
            return None;
        }
        state.port.map(|port| (port, state.password.clone()))
    }

    async fn child_alive(&self) -> bool {
        lock_or_recover(&self.state).await.child.is_running()
    }

    /// Starts VLC if needed. When `initial_uri` is given, the media is passed
    /// on the command line so the first cast does not depend on `in_play`.
    async fn ensure_started(
        &self,
        initial_uri: Option<&str>,
        start_secs: f64,
    ) -> Result<(u16, String), PlayerError> {
        let _starting = lock_or_recover(&self.start).await;
        if let Some(connection) = self.connection().await {
            return Ok(connection);
        }

        // 端口探测与 spawn 之间仍有极小的竞争窗口。失败时换一个端口重试，
        // 而不是把一次偶发的端口占用当成致命错误。
        let mut last_error = None;
        for _ in 0..config::VLC_SPAWN_RETRIES {
            match self.spawn_with_port(initial_uri, start_secs).await {
                Ok(connection) => return Ok(connection),
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| PlayerError::Other(interface_unavailable())))
    }

    async fn spawn_with_port(
        &self,
        initial_uri: Option<&str>,
        start_secs: f64,
    ) -> Result<(u16, String), PlayerError> {
        let port = reserve_local_port()?;
        let password = Uuid::new_v4().simple().to_string();
        tracing::debug!("starting VLC: {} (http port {port})", self.path);
        let (volume, muted) = {
            let state = lock_or_recover(&self.state).await;
            (state.volume, state.muted)
        };

        let command = self.startup_command(port, &password, volume, muted, initial_uri, start_secs);
        let child = spawn_mapped(command, &self.path)?;

        {
            let mut state = lock_or_recover(&self.state).await;
            state.child.adopt(child);
            state.port = Some(port);
            state.password = password.clone();
            state.state = TransportState::NoMedia;
            state.position_secs = 0.0;
            state.duration_secs = None;
        }

        self.wait_for_interface(port, &password).await?;
        Ok((port, password))
    }

    /// Builds the VLC command line: HTTP control interface, no single-instance
    /// lock, and the initial media (plus start time) when there is one.
    fn startup_command(
        &self,
        port: u16,
        password: &str,
        volume: u8,
        muted: bool,
        initial_uri: Option<&str>,
        start_secs: f64,
    ) -> tokio::process::Command {
        let mut command = player_command(&self.path);
        command
            .arg("--extraintf=http")
            .arg(format!("--http-host={}", config::VLC_HTTP_HOST))
            .arg(format!("--http-port={port}"))
            .arg(format!("--http-password={password}"))
            .arg("--no-one-instance")
            .arg("--no-video-title-show")
            .arg("--no-qt-privacy-ask")
            .arg(format!(
                "--volume={}",
                if muted { 0 } else { volume_arg(volume) }
            ))
            .args(&self.extra_args);
        if start_secs > 0.0 {
            command.arg(format!("--start-time={}", start_secs.max(0.0)));
        }
        if let Some(uri) = initial_uri {
            command.arg(media_input(uri));
        }
        command
    }

    /// Polls the control interface until it answers, giving up when the
    /// process dies or the attempts run out.
    async fn wait_for_interface(&self, port: u16, password: &str) -> Result<(), PlayerError> {
        for _ in 0..config::VLC_START_ATTEMPTS {
            if self.status_at(port, password).await.is_ok() {
                tracing::debug!("VLC control interface connected on port {port}");
                return Ok(());
            }
            if !self.child_alive().await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(config::VLC_CONNECT_INTERVAL_MS)).await;
        }

        {
            let mut state = lock_or_recover(&self.state).await;
            state.child.kill();
            state.port = None;
            state.state = TransportState::NoMedia;
        }
        tracing::warn!("VLC control interface did not become ready: {}", self.path);
        Err(PlayerError::Other(interface_unavailable()))
    }

    /// 控制端点交给 `url::Url` 拼装，端口与路径变化时不会产出无效地址。
    fn status_url(&self, port: u16) -> Url {
        let mut url = Url::parse(&format!("http://{}:{port}", config::VLC_HTTP_HOST))
            .expect("VLC 控制主机是编译期常量");
        url.set_path(config::VLC_STATUS_PATH);
        url
    }

    /// Sends a request to the control endpoint and checks the HTTP status.
    async fn request_at(
        &self,
        port: u16,
        password: &str,
        params: &[(&str, String)],
    ) -> Result<reqwest::Response, PlayerError> {
        let response = self
            .http
            .get(self.status_url(port))
            .basic_auth("", Some(password))
            .query(params)
            .send()
            .await
            .map_err(|error| PlayerError::Other(format!("VLC 控制接口: {error}")))?;
        if !response.status().is_success() {
            return Err(PlayerError::Other(format!(
                "VLC 控制接口返回状态 {}",
                response.status()
            )));
        }
        Ok(response)
    }

    async fn status_at(&self, port: u16, password: &str) -> Result<Value, PlayerError> {
        self.request_at(port, password, &[])
            .await?
            .json::<Value>()
            .await
            .map_err(|error| PlayerError::Other(format!("VLC 状态解析失败: {error}")))
    }

    async fn command_at(
        &self,
        port: u16,
        password: &str,
        params: &[(&str, String)],
    ) -> Result<(), PlayerError> {
        self.request_at(port, password, params).await?;
        Ok(())
    }

    async fn running_connection(&self) -> Result<(u16, String), PlayerError> {
        self.connection().await.ok_or_else(PlayerError::not_running)
    }

    /// Applies the session state that follows a `load` command.
    async fn remember_loaded(&self, uri: &str, title: Option<&str>, start_secs: f64) {
        let mut state = lock_or_recover(&self.state).await;
        state.uri = Some(uri.to_string());
        state.title = title.map(ToString::to_string);
        state.state = TransportState::Playing;
        state.position_secs = start_secs.max(0.0);
        state.duration_secs = None;
        state.speed = 1.0;
    }

    fn snapshot_from(state: &VlcState) -> PlayerSnapshot {
        if state.state == TransportState::NoMedia {
            return PlayerSnapshot::default();
        }
        PlayerSnapshot {
            state: state.state,
            uri: state.uri.clone(),
            title: state.title.clone(),
            duration_secs: state.duration_secs,
            position_secs: state.position_secs,
            speed: state.speed,
            volume: state.volume,
            muted: state.muted,
        }
    }
}

/// Error reported when the control interface never answers.
fn interface_unavailable() -> String {
    "VLC 控制接口未就绪，请确认已安装 VLC 且未被安全软件拦截".to_string()
}

#[async_trait]
impl MediaPlayer for VlcPlayer {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        start_secs: f64,
    ) -> Result<(), PlayerError> {
        platform::ensure_player_support()?;
        let was_running = self.connection().await.is_some();
        let (port, password) = self.ensure_started(Some(uri), start_secs).await?;

        if was_running {
            self.command_at(
                port,
                &password,
                &[
                    ("command", "in_play".to_string()),
                    ("input", media_input(uri)),
                ],
            )
            .await?;
            if start_secs > 0.0 {
                let _ = self
                    .command_at(
                        port,
                        &password,
                        &[
                            ("command", "seek".to_string()),
                            ("val", format!("{}", start_secs.max(0.0))),
                        ],
                    )
                    .await;
            }
        }

        let muted = lock_or_recover(&self.state).await.muted;
        if muted {
            let _ = self
                .command_at(
                    port,
                    &password,
                    &[("command", "volume".to_string()), ("val", "0".to_string())],
                )
                .await;
        }
        self.remember_loaded(uri, title, start_secs).await;
        Ok(())
    }

    async fn play(&self) -> Result<(), PlayerError> {
        let (port, password) = self.running_connection().await?;
        let status = self.status_at(port, &password).await?;
        if status_state(&status) != TransportState::Playing {
            self.command_at(port, &password, &[("command", "pl_play".to_string())])
                .await?;
        }
        lock_or_recover(&self.state).await.state = TransportState::Playing;
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlayerError> {
        let (port, password) = self.running_connection().await?;
        let status = self.status_at(port, &password).await?;
        match status_state(&status) {
            TransportState::Playing => {
                self.command_at(port, &password, &[("command", "pl_pause".to_string())])
                    .await?;
            }
            TransportState::Paused => {}
            _ => return Ok(()),
        }
        lock_or_recover(&self.state).await.state = TransportState::Paused;
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlayerError> {
        if let Some((port, password)) = self.connection().await {
            let _ = self
                .command_at(port, &password, &[("command", "pl_stop".to_string())])
                .await;
        }
        let mut state = lock_or_recover(&self.state).await;
        state.state = TransportState::Stopped;
        state.position_secs = 0.0;
        Ok(())
    }

    async fn seek(&self, position_secs: f64) -> Result<(), PlayerError> {
        let position = position_secs.max(0.0);
        let (port, password) = self.running_connection().await?;
        self.command_at(
            port,
            &password,
            &[
                ("command", "seek".to_string()),
                ("val", format!("{position}")),
            ],
        )
        .await?;
        lock_or_recover(&self.state).await.position_secs = position;
        Ok(())
    }

    async fn set_volume(&self, volume: u8) -> Result<(), PlayerError> {
        let volume = volume.min(config::MAX_VOLUME);
        let muted = {
            let mut state = lock_or_recover(&self.state).await;
            state.volume = volume;
            state.muted
        };
        if let Some((port, password)) = self.connection().await {
            let value = if muted { 0 } else { volume_arg(volume) };
            self.command_at(
                port,
                &password,
                &[
                    ("command", "volume".to_string()),
                    ("val", value.to_string()),
                ],
            )
            .await?;
        }
        Ok(())
    }

    async fn set_mute(&self, muted: bool) -> Result<(), PlayerError> {
        let volume = {
            let mut state = lock_or_recover(&self.state).await;
            state.muted = muted;
            state.volume
        };
        if let Some((port, password)) = self.connection().await {
            let value = if muted { 0 } else { volume_arg(volume) };
            self.command_at(
                port,
                &password,
                &[
                    ("command", "volume".to_string()),
                    ("val", value.to_string()),
                ],
            )
            .await?;
        }
        Ok(())
    }

    async fn set_speed(&self, speed: f64) -> Result<(), PlayerError> {
        let speed = speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED);
        let (port, password) = self.running_connection().await?;
        self.command_at(
            port,
            &password,
            &[("command", "rate".to_string()), ("val", format!("{speed}"))],
        )
        .await?;
        lock_or_recover(&self.state).await.speed = speed;
        Ok(())
    }

    async fn snapshot(&self) -> Option<PlayerSnapshot> {
        let (port, password) = self.connection().await?;

        match self.status_at(port, &password).await {
            Ok(status) => {
                let mut state = lock_or_recover(&self.state).await;
                Self::absorb_status(&mut state, &status);
                Some(Self::snapshot_from(&state))
            }
            Err(error) => {
                if self.child_alive().await {
                    tracing::debug!("VLC status unavailable: {error}");
                    let state = lock_or_recover(&self.state).await;
                    Some(Self::snapshot_from(&state))
                } else {
                    None
                }
            }
        }
    }

    async fn available(&self) -> bool {
        platform::supports_internal_players() && platform::resolve_executable(&self.path)
    }
}

impl VlcPlayer {
    /// Copies the fields of one `status.json` response into the cached state.
    fn absorb_status(state: &mut VlcState, status: &Value) {
        let transport = status_state(status);
        let position = status["time"].as_f64().unwrap_or(0.0).max(0.0);
        let duration = status["length"].as_f64().filter(|value| *value > 0.0);
        let rate = status["rate"].as_f64().unwrap_or(1.0);
        let raw_volume = status["volume"].as_f64();
        let title = status
            .pointer("/information/category/meta/title")
            .and_then(Value::as_str)
            .or_else(|| {
                status
                    .pointer("/information/category/meta/filename")
                    .and_then(Value::as_str)
            })
            .map(ToString::to_string);

        if !state.muted {
            if let Some(raw) = raw_volume {
                state.volume = volume_percent(raw);
            }
        }
        state.state = transport;
        state.position_secs = position;
        state.duration_secs = duration;
        state.speed = rate;
        if let Some(title) = title.filter(|title| !title.is_empty()) {
            state.title = Some(title);
        }
    }
}

fn reserve_local_port() -> Result<u16, PlayerError> {
    // 端口只能在 VLC 绑定之前短暂保留。保留 listener 直到 spawn 之前会让
    // VLC 无法绑定；这里改为内核分配后立即释放，并把“是否真的可用”交给
    // 启动后的 HTTP 探测判定，失败时整体重试而不是复用半启动状态。
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

/// VLC's HTTP interface exposes volume as 0..=512 where 256 is 100%.
fn volume_arg(percent: u8) -> u16 {
    (f64::from(percent.min(config::MAX_VOLUME)) * VLC_VOLUME_MAX / 100.0)
        .round()
        .clamp(0.0, VLC_VOLUME_MAX * 2.0) as u16
}

fn volume_percent(raw: f64) -> u8 {
    (raw * 100.0 / VLC_VOLUME_MAX)
        .round()
        .clamp(0.0, f64::from(config::MAX_VOLUME)) as u8
}

fn status_state(status: &Value) -> TransportState {
    match status["state"].as_str().unwrap_or("stopped") {
        "playing" => TransportState::Playing,
        "paused" => TransportState::Paused,
        _ => TransportState::Stopped,
    }
}

/// VLC's HTTP command expects a URI, not a Windows path.
fn media_input(uri: &str) -> String {
    let uri = uri.trim();
    if uri.is_empty() {
        return String::new();
    }
    let has_scheme = uri.contains("://")
        || uri
            .get(..5)
            .is_some_and(|p| p.eq_ignore_ascii_case("file:"));
    if has_scheme {
        return uri.to_string();
    }
    let path = Path::new(uri);
    if path.is_absolute() {
        if let Ok(url) = Url::from_file_path(path) {
            return url.to_string();
        }
    }
    uri.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_local_paths_to_file_urls() {
        assert_eq!(
            media_input(r"C:\Media\demo.mp4"),
            "file:///C:/Media/demo.mp4"
        );
        assert_eq!(
            media_input("https://example.com/demo.mp4"),
            "https://example.com/demo.mp4"
        );
    }

    #[test]
    fn maps_volume_between_percent_and_vlc_scale() {
        assert_eq!(volume_arg(0), 0);
        assert_eq!(volume_arg(50), 128);
        assert_eq!(volume_arg(100), 256);
        assert_eq!(volume_percent(256.0), 100);
        assert_eq!(volume_percent(128.0), 50);
        assert_eq!(volume_percent(512.0), 100);
    }

    #[test]
    fn maps_vlc_states() {
        assert_eq!(
            status_state(&serde_json::json!({"state": "playing"})),
            TransportState::Playing
        );
        assert_eq!(
            status_state(&serde_json::json!({"state": "paused"})),
            TransportState::Paused
        );
        assert_eq!(
            status_state(&serde_json::json!({"state": "stopped"})),
            TransportState::Stopped
        );
    }
}
