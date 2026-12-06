use std::sync::Arc;

use tokio::sync::RwLock;

use crate::domain::{DeviceStatus, DomainEvent, MediaSession, PlayerAdapter, Settings};
use crate::error::PlayerError;

use super::device::{DeviceRuntime, DeviceState};
use super::dto::AppStatus;
use super::playback::{Playback, TransportCommand};
use super::ports::{EventSink, MediaPlayerFactory, MediaRelay};
use super::registry::PlayerRegistry;

/// Application facade: assembles the read model and coordinates the three
/// focused components (persisted settings, playback session, device status).
pub struct Runtime {
    settings: RwLock<Settings>,
    playback: Playback,
    device: DeviceState,
    events: Arc<dyn EventSink>,
    registry: Arc<PlayerRegistry>,
    udn: String,
}

impl Runtime {
    #[cfg(test)]
    pub fn new(
        settings: Settings,
        factory: Arc<dyn MediaPlayerFactory>,
        events: Arc<dyn EventSink>,
        udn: String,
    ) -> Self {
        Self::with_relay(settings, factory, events, udn, None)
    }

    pub fn with_relay(
        settings: Settings,
        factory: Arc<dyn MediaPlayerFactory>,
        events: Arc<dyn EventSink>,
        udn: String,
        relay: Option<Arc<dyn MediaRelay>>,
    ) -> Self {
        let settings = settings.normalized();
        let port = settings.http_port;
        let registry = Arc::new(PlayerRegistry::new(factory.clone()));
        let playback = Playback::with_relay(&settings, factory, events.clone(), relay);
        Self {
            settings: RwLock::new(settings),
            playback,
            device: DeviceState::new(port),
            events,
            registry,
            udn,
        }
    }

    pub fn udn(&self) -> &str {
        &self.udn
    }

    pub fn registry(&self) -> &Arc<PlayerRegistry> {
        &self.registry
    }

    /// Re-resolves the plugin-declared catalog and publishes availability.
    pub async fn refresh_players(&self) {
        self.registry.refresh().await;
        self.publish_status().await;
    }

    pub async fn adapters(&self) -> Vec<PlayerAdapter> {
        self.registry.adapters().await
    }

    pub async fn settings(&self) -> Settings {
        self.settings.read().await.clone()
    }

    pub async fn session(&self) -> MediaSession {
        self.playback.session().await
    }

    /// Narrow read for stream handlers: they only need the current URI, not a
    /// full status snapshot with settings and the complete adapter catalog.
    pub async fn session_uri(&self) -> Option<String> {
        self.playback.session().await.uri
    }

    /// Whether the session is currently owned by the browser receiver page.
    pub async fn is_browser_target(&self) -> bool {
        self.playback.is_browser_target().await
    }

    pub fn volume(&self) -> u8 {
        self.playback.volume()
    }

    pub fn muted(&self) -> bool {
        self.playback.muted()
    }

    pub async fn status(&self) -> AppStatus {
        let settings = self.settings.read().await.clone();
        let session = self.playback.session().await;
        let device = self.device.snapshot().await;
        let port = if device.port == 0 {
            settings.http_port
        } else {
            device.port
        };

        AppStatus {
            device: DeviceStatus {
                running: device.running,
                friendly_name: settings.friendly_name.clone(),
                udn: self.udn.clone(),
                address: device.address,
                port,
                interfaces: device.interfaces,
                session,
                volume: self.playback.volume(),
                muted: self.playback.muted(),
            },
            settings,
            players: self.registry.adapters().await,
            player_available: device.player_available,
            player_error: device.player_error,
        }
    }

    pub async fn apply_settings(&self, settings: Settings) -> AppStatus {
        let settings = settings.normalized();
        let adapters = self.registry.adapters().await;
        self.playback.apply_settings(&adapters).await;
        *self.settings.write().await = settings;
        self.check_player().await;
        tracing::info!("runtime settings applied");
        self.status().await
    }

    /// Re-binds the active playback target after the catalog changed (for
    /// example when a plugin or the built-in plugin was disabled).
    pub async fn refresh_active_player(&self) {
        let adapters = self.registry.adapters().await;
        self.playback.apply_settings(&adapters).await;
        self.check_player().await;
    }

    /// Checks the adapter that currently owns playback rather than always
    /// checking the first catalog entry.
    pub async fn check_player(&self) {
        let selection = self.playback.selection().await;
        let adapters = self.registry.adapters().await;
        let active = adapters
            .iter()
            .find(|adapter| adapter.id == selection.id && adapter.enabled)
            .or_else(|| adapters.iter().find(|adapter| adapter.enabled))
            .cloned();

        let available = match &active {
            Some(adapter) if adapter.transport == crate::domain::PlayerTransport::Browser => true,
            Some(_) => self.playback.player().await.available().await,
            None => false,
        };

        match &active {
            Some(adapter) => tracing::debug!(
                "checking player: name={}, transport={:?}, executable={}",
                adapter.name,
                adapter.transport,
                adapter.executable
            ),
            None => tracing::debug!("checking player: no adapters configured"),
        }

        self.device
            .set_player_health(
                available,
                if available {
                    None
                } else {
                    active.map(|adapter| format!("{} 不可用：{}", adapter.name, adapter.executable))
                },
            )
            .await;
        tracing::info!("player health: available={available}");
        self.publish_status().await;
    }

    pub async fn transport(&self, command: TransportCommand) -> Result<AppStatus, PlayerError> {
        self.playback.transport(command).await?;
        Ok(self.publish_status().await)
    }

    /// Queues an incoming cast. Playback starts only after the user picks an
    /// adapter in the app, so no player process is launched here.
    pub async fn set_media(
        &self,
        uri: String,
        metadata: Option<String>,
        title: Option<String>,
    ) -> Result<(), PlayerError> {
        self.playback.set_media(uri, metadata, title).await?;
        self.publish_status().await;
        Ok(())
    }

    /// Starts the pending cast with the adapter chosen in the picker.
    /// `adapter_id` identifies the catalog entry; `None` picks the first
    /// enabled adapter.
    #[cfg(test)]
    pub async fn select_cast(&self, adapter_id: Option<String>) -> Result<AppStatus, PlayerError> {
        self.select_cast_with_result(adapter_id)
            .await
            .map(|(status, _)| status)
    }

    /// Same as `select_cast`, but also reports whether this call consumed the
    /// pending cast. The command layer uses that to avoid opening a browser
    /// receiver twice for two rapid clicks.
    pub async fn select_cast_with_result(
        &self,
        adapter_id: Option<String>,
    ) -> Result<(AppStatus, bool), PlayerError> {
        let adapters = self.registry.adapters().await;
        let selected = self.playback.select_cast(adapter_id, &adapters).await?;
        Ok((self.publish_status().await, selected))
    }

    pub async fn dismiss_cast(&self) -> AppStatus {
        self.playback.dismiss_cast().await;
        self.publish_status().await
    }

    /// Progress reported by the browser receiver so DLNA controllers and the
    /// dashboard see the same position as the browser video.
    pub async fn report_browser_progress(&self, position_secs: f64, duration_secs: Option<f64>) {
        if self
            .playback
            .report_browser_progress(position_secs, duration_secs)
            .await
        {
            self.publish_status().await;
        }
    }

    pub async fn refresh_from_player(&self) {
        if self.playback.refresh_from_player().await {
            self.publish_status().await;
        }
    }

    pub async fn set_device(&self, device: DeviceRuntime) {
        let running = device.running;
        let address = device.address.clone();
        self.device.replace(device).await;
        self.events.emit(&DomainEvent::Device { running, address });
        self.publish_status().await;
    }

    async fn publish_status(&self) -> AppStatus {
        let status = self.status().await;
        self.events.emit_status(&status);
        status
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use url::Url;

    use super::*;
    use crate::application::ports::{MediaPlayer, PlayerSnapshot};
    use crate::config;
    use crate::domain::{PluginPlayer, TransportState};
    use crate::error::PlayerError;
    use crate::infrastructure::player::MockPlayer;

    struct RecordingRelay;

    impl MediaRelay for RecordingRelay {
        fn url_for(&self, uri: &str) -> Option<String> {
            let mut url = Url::parse(&format!(
                "http://127.0.0.1:{}/player/stream/token",
                config::DEFAULT_HTTP_PORT
            ))
            .ok()?;
            url.query_pairs_mut().append_pair("src", uri);
            Some(url.into())
        }

        fn is_relay_url(&self, uri: &str) -> bool {
            let Ok(url) = Url::parse(uri) else {
                return false;
            };
            url.scheme() == "http"
                && url.host_str() == Some("127.0.0.1")
                && url.port() == Some(config::DEFAULT_HTTP_PORT)
                && url.path() == "/player/stream/token"
        }
    }

    struct FixedFactory(Arc<MockPlayer>);

    #[async_trait]
    impl MediaPlayerFactory for FixedFactory {
        fn create(&self, _player: &PlayerAdapter) -> Arc<dyn MediaPlayer> {
            self.0.clone()
        }

        fn probe(&self, _player: &PlayerAdapter) -> bool {
            true
        }
    }

    struct RecordingFactory {
        player: Arc<MockPlayer>,
        created: Mutex<Vec<String>>,
    }

    impl RecordingFactory {
        fn paths(&self) -> Vec<String> {
            self.created
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    #[async_trait]
    impl MediaPlayerFactory for RecordingFactory {
        fn create(&self, player: &PlayerAdapter) -> Arc<dyn MediaPlayer> {
            self.created
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(player.executable.clone());
            self.player.clone()
        }

        fn probe(&self, _player: &PlayerAdapter) -> bool {
            true
        }
    }

    struct NullSink;

    impl EventSink for NullSink {
        fn emit(&self, _event: &DomainEvent) {}
        fn emit_status(&self, _status: &AppStatus) {}
    }

    /// Player double whose control commands succeed but change nothing, so a
    /// test can prove the application does not manufacture state locally.
    struct InertPlayer {
        snapshot: Mutex<PlayerSnapshot>,
    }

    impl InertPlayer {
        fn new() -> Self {
            Self {
                snapshot: Mutex::new(PlayerSnapshot::default()),
            }
        }
    }

    #[async_trait]
    impl MediaPlayer for InertPlayer {
        async fn load(
            &self,
            uri: &str,
            title: Option<&str>,
            start_secs: f64,
        ) -> Result<(), PlayerError> {
            let mut snapshot = self
                .snapshot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *snapshot = PlayerSnapshot {
                state: TransportState::Playing,
                uri: Some(uri.to_string()),
                title: title.map(ToString::to_string),
                duration_secs: Some(120.0),
                position_secs: start_secs.max(0.0),
                speed: 1.0,
                volume: 80,
                muted: false,
            };
            Ok(())
        }

        async fn play(&self) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn pause(&self) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn stop(&self) -> Result<(), PlayerError> {
            self.snapshot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .state = TransportState::Stopped;
            Ok(())
        }

        async fn seek(&self, _position_secs: f64) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn set_volume(&self, _volume: u8) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn set_mute(&self, _muted: bool) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn set_speed(&self, _speed: f64) -> Result<(), PlayerError> {
            Ok(())
        }

        async fn snapshot(&self) -> Option<PlayerSnapshot> {
            self.snapshot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
                .into()
        }

        async fn available(&self) -> bool {
            true
        }
    }

    struct InertFactory(Arc<InertPlayer>);

    #[async_trait]
    impl MediaPlayerFactory for InertFactory {
        fn create(&self, _player: &PlayerAdapter) -> Arc<dyn MediaPlayer> {
            self.0.clone()
        }

        fn probe(&self, _player: &PlayerAdapter) -> bool {
            true
        }
    }

    fn runtime() -> (Runtime, Arc<MockPlayer>) {
        let player = Arc::new(MockPlayer::new());
        let runtime = Runtime::new(
            Settings::default(),
            Arc::new(FixedFactory(player.clone())),
            Arc::new(NullSink),
            "uuid:test".to_string(),
        );
        (runtime, player)
    }

    fn recording_runtime(settings: Settings) -> (Runtime, Arc<RecordingFactory>) {
        let player = Arc::new(MockPlayer::new());
        let factory = Arc::new(RecordingFactory {
            player,
            created: Mutex::new(Vec::new()),
        });
        let runtime = Runtime::new(
            settings,
            factory.clone(),
            Arc::new(NullSink),
            "uuid:test".to_string(),
        );
        (runtime, factory)
    }

    /// A plugin-contributed mpv adapter with an optional executable and a
    /// proxy flag, plus a browser contribution: the catalog a runtime test
    /// expects unless it declares something else.
    fn mpv_player(executable: Option<&str>, proxy: bool) -> PluginPlayer {
        PluginPlayer {
            plugin_id: "dev.test".to_string(),
            player_id: "mpv".to_string(),
            name: "MPV".to_string(),
            transport: crate::domain::PlayerTransport::MpvIpc,
            executable: executable.unwrap_or("mpv").to_string(),
            entry: None,
            args: Vec::new(),
            proxy,
            capabilities: crate::domain::default_capabilities(),
        }
    }

    fn browser_player() -> PluginPlayer {
        PluginPlayer {
            plugin_id: "dev.test".to_string(),
            player_id: "browser".to_string(),
            name: "浏览器接收".to_string(),
            transport: crate::domain::PlayerTransport::Browser,
            executable: String::new(),
            entry: None,
            args: Vec::new(),
            proxy: false,
            capabilities: crate::domain::default_capabilities(),
        }
    }

    const MPV_ID: &str = "plugin:dev.test:mpv";

    #[tokio::test]
    async fn incoming_cast_waits_without_starting_the_player() {
        let (runtime, player) = runtime();

        runtime
            .set_media(
                "http://example.com/demo.mp4".to_string(),
                None,
                Some("Demo".to_string()),
            )
            .await
            .unwrap();

        let session = runtime.session().await;
        assert!(session.is_pending());
        assert_eq!(session.target, None);
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::NoMedia
        );

        // Controller commands must not start playback while waiting for a pick.
        runtime.transport(TransportCommand::Play).await.unwrap();
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::NoMedia
        );
        assert!(runtime.session().await.is_pending());
    }

    #[tokio::test]
    async fn selecting_a_plugin_mpv_starts_the_player() {
        let (runtime, player) = runtime();
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv.exe"), false),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();

        let session = runtime.session().await;
        assert_eq!(session.target.as_deref(), Some(MPV_ID));
        assert_eq!(session.state, TransportState::Playing);
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::Playing
        );
    }

    #[tokio::test]
    async fn controlled_commands_adopt_the_player_snapshot_not_the_request() {
        let player = Arc::new(InertPlayer::new());
        let runtime = Runtime::new(
            Settings::default(),
            Arc::new(InertFactory(player)),
            Arc::new(NullSink),
            "uuid:test".to_string(),
        );
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv.exe"), false),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();

        runtime
            .transport(TransportCommand::Volume { volume: 25 })
            .await
            .unwrap();
        runtime
            .transport(TransportCommand::Mute { muted: true })
            .await
            .unwrap();
        runtime
            .transport(TransportCommand::Seek {
                position_secs: 42.0,
            })
            .await
            .unwrap();

        assert_eq!(runtime.volume(), 80);
        assert!(!runtime.muted());
        assert_eq!(runtime.session().await.position_secs, 0.0);
    }

    #[tokio::test]
    async fn selecting_browser_keeps_the_player_closed() {
        let (runtime, player) = runtime();

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime
            .select_cast(Some("builtin:browser".to_string()))
            .await
            .unwrap();

        let session = runtime.session().await;
        assert_eq!(session.target.as_deref(), Some("builtin:browser"));
        assert_eq!(session.state, TransportState::Playing);
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::NoMedia
        );

        // Browser progress must not be overwritten by the idle player.
        runtime.report_browser_progress(42.0, Some(120.0)).await;
        runtime.refresh_from_player().await;
        let session = runtime.session().await;
        assert_eq!(session.position_secs, 42.0);
        assert_eq!(session.duration_secs, Some(120.0));
    }

    #[tokio::test]
    async fn a_new_cast_reuses_the_active_browser_target() {
        let (runtime, player) = runtime();

        runtime
            .set_media("http://example.com/a.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime
            .select_cast(Some("builtin:browser".to_string()))
            .await
            .unwrap();
        runtime
            .set_media("http://example.com/b.mp4".to_string(), None, None)
            .await
            .unwrap();

        let session = runtime.session().await;
        assert_eq!(session.uri.as_deref(), Some("http://example.com/b.mp4"));
        assert_eq!(session.target.as_deref(), Some("builtin:browser"));
        assert_eq!(session.state, TransportState::Playing);
        assert!(!session.is_pending());
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::NoMedia
        );
    }

    #[tokio::test]
    async fn a_new_cast_reloads_the_active_internal_target() {
        let (runtime, player) = runtime();
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv.exe"), false),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("http://example.com/a.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();
        runtime
            .set_media("http://example.com/b.mp4".to_string(), None, None)
            .await
            .unwrap();

        let session = runtime.session().await;
        assert_eq!(session.target.as_deref(), Some(MPV_ID));
        assert_eq!(session.state, TransportState::Playing);
        assert!(!session.is_pending());
        assert_eq!(
            player.snapshot().await.expect("snapshot").uri.as_deref(),
            Some("http://example.com/b.mp4")
        );
    }

    #[tokio::test]
    async fn relay_url_from_player_does_not_replace_the_session_source() {
        let player = Arc::new(MockPlayer::new());
        let runtime = Runtime::with_relay(
            Settings::default(),
            Arc::new(FixedFactory(player)),
            Arc::new(NullSink),
            "uuid:test".to_string(),
            Some(Arc::new(RecordingRelay)),
        );
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv.exe"), true),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("https://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();
        runtime.refresh_from_player().await;

        let session = runtime.session().await;
        assert_eq!(session.uri.as_deref(), Some("https://example.com/demo.mp4"));
    }

    #[tokio::test]
    async fn selecting_an_adapter_uses_the_chosen_executable() {
        let (runtime, factory) = recording_runtime(Settings::default());
        let mut living_room = mpv_player(Some("C:\\tools\\mpv-a.exe"), false);
        living_room.player_id = "living-room".to_string();
        living_room.name = "客厅".to_string();
        let mut bedroom = mpv_player(Some("C:\\tools\\mpv-b.exe"), false);
        bedroom.player_id = "bedroom".to_string();
        bedroom.name = "卧室".to_string();
        runtime
            .registry()
            .set_plugins(vec![living_room, bedroom, browser_player()])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime
            .select_cast(Some("plugin:dev.test:bedroom".to_string()))
            .await
            .unwrap();

        assert_eq!(
            factory.paths().last().map(String::as_str),
            Some("C:\\tools\\mpv-b.exe")
        );
        assert_eq!(
            runtime.session().await.target.as_deref(),
            Some("plugin:dev.test:bedroom")
        );
    }

    #[tokio::test]
    async fn rejecting_unknown_player_keeps_the_cast_pending() {
        let (runtime, _player) = runtime();

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        let result = runtime.select_cast(Some("missing".to_string())).await;

        assert!(result.is_err());
        assert!(runtime.session().await.is_pending());
    }

    #[tokio::test]
    async fn renaming_a_player_does_not_replace_the_running_process() {
        let (runtime, factory) = recording_runtime(Settings::default());
        let mut renamed = mpv_player(Some("C:\\tools\\mpv.exe"), false);
        renamed.name = "客厅".to_string();
        runtime
            .registry()
            .set_plugins(vec![renamed, browser_player()])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();
        let mut renamed = mpv_player(Some("C:\\tools\\mpv.exe"), false);
        renamed.name = "书房".to_string();
        runtime
            .registry()
            .set_plugins(vec![renamed, browser_player()])
            .await;
        runtime.apply_settings(runtime.settings().await).await;

        assert_eq!(
            factory.paths().last().map(String::as_str),
            Some("C:\\tools\\mpv.exe")
        );
    }

    #[tokio::test]
    async fn changing_the_active_player_executable_reloads_the_current_media() {
        let (runtime, factory) = recording_runtime(Settings::default());
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv-a.exe"), false),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();

        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv-b.exe"), false),
                browser_player(),
            ])
            .await;
        runtime.apply_settings(runtime.settings().await).await;

        assert_eq!(
            factory.paths().last().map(String::as_str),
            Some("C:\\tools\\mpv-b.exe")
        );
        assert_eq!(runtime.session().await.target.as_deref(), Some(MPV_ID));
    }

    #[tokio::test]
    #[cfg(not(lumacast_lite))]
    async fn disabling_the_active_adapter_retargets_the_session_to_the_fallback() {
        let (runtime, _factory) = recording_runtime(Settings::default());
        runtime
            .registry()
            .set_builtin_disabled(
                [config::BUILTIN_MPV_ADAPTER_ID.to_string()]
                    .into_iter()
                    .collect(),
            )
            .await;
        runtime
            .registry()
            .set_plugins(vec![
                mpv_player(Some("C:\\tools\\mpv.exe"), false),
                browser_player(),
            ])
            .await;

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.select_cast(Some(MPV_ID.to_string())).await.unwrap();
        assert_eq!(runtime.session().await.target.as_deref(), Some(MPV_ID));

        runtime.registry().set_plugins(vec![browser_player()]).await;
        runtime.apply_settings(runtime.settings().await).await;

        assert_eq!(
            runtime.session().await.target.as_deref(),
            Some(config::BUILTIN_BROWSER_ADAPTER_ID)
        );
    }

    #[tokio::test]
    async fn dismissing_a_pending_cast_clears_the_session() {
        let (runtime, player) = runtime();

        runtime
            .set_media("http://example.com/demo.mp4".to_string(), None, None)
            .await
            .unwrap();
        runtime.dismiss_cast().await;

        assert_eq!(runtime.session().await.state, TransportState::NoMedia);
        assert_eq!(runtime.session().await.uri, None);
        assert_eq!(
            player.snapshot().await.expect("snapshot").state,
            TransportState::NoMedia
        );
    }
}
