use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use serde::Deserialize;
use tokio::sync::{Mutex, RwLock};

use crate::config;
use crate::domain::{DomainEvent, MediaSession, PlayerAdapter, Settings, TransportState, Volume};
use crate::error::PlayerError;

use super::ports::{EventSink, MediaPlayer, MediaPlayerFactory, MediaRelay};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransportCommand {
    Play,
    Pause,
    Stop,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_secs: f64,
    },
    #[serde(rename_all = "camelCase")]
    Volume {
        volume: u8,
    },
    #[serde(rename_all = "camelCase")]
    Mute {
        muted: bool,
    },
    Speed {
        speed: f64,
    },
}

/// Media waiting for a cast target, captured before the player is opened.
struct PendingCast {
    uri: String,
    title: Option<String>,
    position_secs: f64,
}

pub struct Playback {
    session: RwLock<MediaSession>,
    volume: AtomicU8,
    muted: AtomicBool,
    player: RwLock<Arc<dyn MediaPlayer>>,
    factory: Arc<dyn MediaPlayerFactory>,
    events: Arc<dyn EventSink>,
    relay: Option<Arc<dyn MediaRelay>>,
    /// The adapter that owns the current session, so executable changes are
    /// visible without another settings lookup.
    selection: RwLock<PlayerAdapter>,
    /// Incremented whenever a controller replaces the pending media. A slow
    /// `select_cast` must not commit a target for media it no longer owns.
    session_revision: AtomicU64,
    /// Serializes cast writes: a picker click and an incoming cast both load
    /// media and commit a target, and the last request must win.
    select_cast_lock: Mutex<()>,
}

impl Playback {
    pub fn with_relay(
        settings: &Settings,
        factory: Arc<dyn MediaPlayerFactory>,
        events: Arc<dyn EventSink>,
        relay: Option<Arc<dyn MediaRelay>>,
    ) -> Self {
        let _ = settings;
        let first = crate::domain::default_adapter();
        let player = factory.create(&first);
        Self {
            session: RwLock::new(MediaSession::default()),
            volume: AtomicU8::new(config::DEFAULT_VOLUME),
            muted: AtomicBool::new(false),
            player: RwLock::new(player),
            factory,
            events,
            relay,
            selection: RwLock::new(first),
            session_revision: AtomicU64::new(0),
            select_cast_lock: Mutex::new(()),
        }
    }

    pub async fn session(&self) -> MediaSession {
        self.session.read().await.clone()
    }

    pub fn volume(&self) -> u8 {
        self.volume.load(Ordering::Relaxed)
    }

    pub fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub async fn player(&self) -> Arc<dyn MediaPlayer> {
        self.player.read().await.clone()
    }

    pub async fn selection(&self) -> PlayerAdapter {
        self.selection.read().await.clone()
    }

    /// Reconciles the player process with an edited adapter list. A name-only
    /// edit keeps the current process; an executable, transport or args change
    /// (or removing the active adapter) creates the replacement and reloads
    /// the current media. A proxy change only reloads the current media.
    /// Returns whether the underlying player was replaced.
    pub async fn apply_settings(&self, adapters: &[PlayerAdapter]) -> bool {
        let current = self.selection.read().await.clone();
        let Some(desired) = active_or_first(adapters, &current.id).cloned() else {
            // No plugin declares a player anymore (for example the built-in
            // plugin was disabled and no external plugin provides one).
            // Drop the session so nothing points at a vanished target.
            if self.session.read().await.target.is_some() {
                // Stop the actual player process before dropping the session;
                // clearing it first would make stop_internal_playback() a no-op
                // and leave an internal player playing an orphaned stream.
                let was_controlled = {
                    let session = self.session.read().await;
                    session.target.is_some() && self.selection.read().await.controllable()
                };
                if was_controlled {
                    self.stop_internal_playback().await;
                }
                self.clear_session().await;
            }
            return false;
        };

        let replaced = adapter_replaced(&current, &desired);
        self.adopt_adapter(&current, &desired, replaced).await;
        self.retarget_session(&desired).await;
        replaced
    }

    /// Installs `desired` as the active adapter. A replaced process is created
    /// and handed the current media again; a proxy-only edit reloads it.
    async fn adopt_adapter(
        &self,
        current: &PlayerAdapter,
        desired: &PlayerAdapter,
        replaced: bool,
    ) {
        if replaced {
            let player = self.factory.create(desired);
            *self.player.write().await = player;
            *self.selection.write().await = desired.clone();
            self.reload_internal_media().await;
            return;
        }

        let proxy_changed = desired.proxy != current.proxy;
        *self.selection.write().await = desired.clone();
        if proxy_changed {
            self.reload_internal_media().await;
        }
    }

    /// Points the session at the adapter that now owns it. Without this a
    /// removed adapter leaves status/DLNA reporting an id the catalog no longer
    /// contains, so the fallback id is committed and broadcast like any other
    /// session change.
    async fn retarget_session(&self, desired: &PlayerAdapter) {
        let target = self.session.read().await.target.clone();
        let stale = target
            .as_deref()
            .is_some_and(|id| id != desired.id.as_str());
        if !stale {
            return;
        }

        let fallback_id = desired.id.clone();
        self.update_session(|session| {
            session.target = Some(fallback_id);
        })
        .await;
    }

    pub async fn transport(&self, command: TransportCommand) -> Result<(), PlayerError> {
        let target = self.session.read().await.target.clone();
        let controlled = self.controlled().await;
        tracing::debug!(
            "transport command: target={target:?}, controlled={controlled}, command={command:?}"
        );

        match command {
            TransportCommand::Volume { volume } => {
                let volume = Volume::new(volume).value();
                if controlled {
                    self.player().await.set_volume(volume).await?;
                    // The player is the source of truth: adopt whatever it
                    // actually applied instead of echoing the requested value.
                    self.refresh_from_player().await;
                } else {
                    self.volume.store(volume, Ordering::Relaxed);
                    self.publish(DomainEvent::Volume {
                        volume,
                        muted: self.muted(),
                    })
                    .await;
                }
            }
            TransportCommand::Mute { muted } => {
                if controlled {
                    self.player().await.set_mute(muted).await?;
                    self.refresh_from_player().await;
                } else {
                    self.muted.store(muted, Ordering::Relaxed);
                    self.publish(DomainEvent::Volume {
                        volume: self.volume(),
                        muted,
                    })
                    .await;
                }
            }
            TransportCommand::Stop => {
                if target.is_none() {
                    // Stop dismisses a cast that is still waiting for a target.
                    self.clear_session().await;
                } else {
                    if controlled {
                        self.player().await.stop().await?;
                    }
                    self.update_session(|session| {
                        session.state = TransportState::Stopped;
                        session.position_secs = 0.0;
                    })
                    .await;
                }
            }
            TransportCommand::Play => {
                if controlled {
                    self.player().await.play().await?;
                }
                if target.is_some() {
                    self.update_session(|session| session.state = TransportState::Playing)
                        .await;
                }
            }
            TransportCommand::Pause => {
                if controlled {
                    self.player().await.pause().await?;
                }
                if target.is_some() {
                    self.update_session(|session| session.state = TransportState::Paused)
                        .await;
                }
            }
            TransportCommand::Seek { position_secs } => {
                let position = position_secs.max(0.0);
                if controlled {
                    self.player().await.seek(position).await?;
                    // Do not store the requested position. The snapshot is the
                    // only accepted position for a controlled player; an
                    // uncontrolled target still needs the requested value so
                    // the receiver page can seek.
                    self.refresh_from_player().await;
                } else {
                    self.update_session(|session| session.position_secs = position)
                        .await;
                }
            }
            TransportCommand::Speed { speed } => {
                let speed = normalize_speed(speed);
                if controlled {
                    self.player().await.set_speed(speed).await?;
                }
                self.update_session(|session| session.speed = speed).await;
            }
        }

        Ok(())
    }

    /// Accepts a new cast. An active target is reused so switching videos does
    /// not ask again; only a cast without a target waits for the picker.
    pub async fn set_media(
        &self,
        uri: String,
        metadata: Option<String>,
        title: Option<String>,
    ) -> Result<(), PlayerError> {
        // A cast and a picker click both write the player and the session.
        // Serializing them on the existing cast lock makes the newest request
        // the last writer instead of letting a slow picker overwrite it.
        let _cast = self.select_cast_lock.lock().await;
        self.next_cast_generation();
        let target = self.session.read().await.target.clone();
        tracing::info!("cast received: target={target:?}");
        tracing::debug!(
            "cast media: title={}, uri={uri}",
            title.as_deref().unwrap_or("untitled")
        );
        self.stop_internal_playback().await;

        let selection = self.selection.read().await.clone();
        // A launch-only player has no control channel, but it still owns the
        // media window: reload it so switching videos never leaves the old
        // file on screen. Browser targets are driven by the receiver page.
        if target.is_some()
            && selection.transport != crate::domain::PlayerTransport::Browser
            && selection.transport.needs_executable()
        {
            let player_uri = self.media_uri(&uri, &selection);
            self.player()
                .await
                .load(&player_uri, title.as_deref(), 0.0)
                .await?;
        }

        let event = {
            let mut session = self.session.write().await;
            session.uri = Some(uri);
            session.metadata = metadata;
            session.title = title;
            session.duration_secs = None;
            session.position_secs = 0.0;
            session.state = if target.is_some() {
                TransportState::Playing
            } else {
                TransportState::Paused
            };
            session.speed = 1.0;
            session.target = target;
            session.touch();
            DomainEvent::Session {
                session: session.clone(),
            }
        };

        self.publish(event).await;
        Ok(())
    }

    /// Starts the pending cast with the adapter chosen in the picker.
    ///
    /// `adapter_id` identifies the adapter; `None` selects the first enabled
    /// one. The browser adapter has no process of its own, so it only records
    /// the target here.
    pub async fn select_cast(
        &self,
        adapter_id: Option<String>,
        adapters: &[PlayerAdapter],
    ) -> Result<bool, PlayerError> {
        let _select = self.select_cast_lock.lock().await;
        tracing::info!("cast target selected: adapter={adapter_id:?}");

        let Some((pending, generation)) = self.pending_cast().await else {
            return Ok(false);
        };
        let chosen = self.resolve_target(adapter_id.as_deref(), adapters)?;
        let loaded = self.open_session(&chosen, &pending).await?;

        match self.commit_pending(&chosen, &pending, generation).await {
            Some(session) => {
                self.publish_state(session).await;
                Ok(true)
            }
            None => {
                // A newer cast replaced the pending media while the player was
                // loading. Stop the stale media and leave the new cast queued.
                if let Some(player) = loaded {
                    let _ = player.stop().await;
                }
                Ok(false)
            }
        }
    }

    /// Captures the media a picker selection would start, together with the
    /// cast generation it belongs to. `None` means no cast is pending.
    async fn pending_cast(&self) -> Option<(PendingCast, u64)> {
        let session = self.session.read().await;
        if !session.is_pending() {
            return None;
        }

        let pending = PendingCast {
            uri: session.uri.clone().unwrap_or_default(),
            title: session.title.clone(),
            position_secs: session.position_secs,
        };
        Some((pending, self.cast_generation()))
    }

    /// Resolves and validates the adapter the picker asked for. `None` picks
    /// the first enabled adapter; an unknown id keeps the cast pending.
    fn resolve_target(
        &self,
        adapter_id: Option<&str>,
        adapters: &[PlayerAdapter],
    ) -> Result<PlayerAdapter, PlayerError> {
        match adapter_id {
            Some(id) => adapters
                .iter()
                .find(|adapter| adapter.id == id)
                .cloned()
                .ok_or_else(|| PlayerError::UnknownPlayer(id.to_string())),
            None => adapters
                .iter()
                .find(|adapter| adapter.enabled)
                .cloned()
                .ok_or_else(|| PlayerError::UnknownPlayer("default".to_string())),
        }
    }

    /// Reuses or creates the player for `chosen` and hands it the pending
    /// media. Returns the process that now holds the media, so a cast that
    /// loses the commit race can stop it.
    async fn open_session(
        &self,
        chosen: &PlayerAdapter,
        pending: &PendingCast,
    ) -> Result<Option<Arc<dyn MediaPlayer>>, PlayerError> {
        if !chosen.transport.needs_executable() {
            // The browser receiver owns playback; only the target is recorded.
            *self.selection.write().await = chosen.clone();
            return Ok(None);
        }

        let current = self.selection.read().await.clone();
        let reusable = current.id == chosen.id
            && current.executable == chosen.executable
            && current.transport == chosen.transport
            && current.args == chosen.args;
        let player = if reusable {
            *self.selection.write().await = chosen.clone();
            self.player().await
        } else {
            let player = self.factory.create(chosen);
            *self.player.write().await = player.clone();
            *self.selection.write().await = chosen.clone();
            player
        };

        let uri = self.media_uri(&pending.uri, chosen);
        player
            .load(&uri, pending.title.as_deref(), pending.position_secs)
            .await?;
        Ok(Some(player))
    }

    /// Commits the pending cast as the session target, but only while it still
    /// owns the media. A newer `set_media` bumps the generation first, so the
    /// last write wins instead of the slower picker click.
    async fn commit_pending(
        &self,
        chosen: &PlayerAdapter,
        pending: &PendingCast,
        generation: u64,
    ) -> Option<MediaSession> {
        let mut session = self.session.write().await;
        let superseded = self.cast_generation() != generation
            || session.target.is_some()
            || session.uri.as_deref() != Some(pending.uri.as_str());
        if superseded {
            tracing::debug!("cast target superseded by a newer cast: {}", chosen.id);
            return None;
        }

        session.target = Some(chosen.id.clone());
        session.state = TransportState::Playing;
        session.touch();
        Some(session.clone())
    }

    /// Broadcasts a committed session to the status and DLNA subscribers.
    async fn publish_state(&self, session: MediaSession) {
        self.publish(DomainEvent::Session { session }).await;
    }

    /// Bumps the cast generation and returns the new value. Every write that
    /// replaces the pending media takes a generation; `select_cast` only
    /// commits the generation it captured.
    fn next_cast_generation(&self) -> u64 {
        self.session_revision.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn cast_generation(&self) -> u64 {
        self.session_revision.load(Ordering::SeqCst)
    }

    pub async fn dismiss_cast(&self) -> bool {
        if self.session.read().await.is_pending() {
            self.clear_session().await;
            true
        } else {
            false
        }
    }

    /// Progress reported by the browser receiver so DLNA controllers and the
    /// dashboard see the same position as the browser video.
    pub async fn report_browser_progress(
        &self,
        position_secs: f64,
        duration_secs: Option<f64>,
    ) -> bool {
        if !self.is_browser_target().await {
            return false;
        }

        let position = position_secs.max(0.0);
        self.update_session(|session| {
            session.position_secs = position;
            if let Some(duration) = duration_secs.filter(|value| value.is_finite() && *value > 0.0)
            {
                session.duration_secs = Some(duration);
            }
            session.touch();
        })
        .await;
        true
    }

    /// Returns whether the session changed and therefore needs to be published.
    pub async fn refresh_from_player(&self) -> bool {
        // Only a controlled player owns the session. Pending and browser casts
        // must not be overwritten by whatever the player last reported.
        if !self.controlled().await {
            return false;
        }

        let Some(snapshot) = self.player().await.snapshot().await else {
            // 播放器通信暂时失败时保留上一帧会话状态；不要把读失败误报成
            // NoMedia 并清空 URI。
            return false;
        };
        let mut events = Vec::new();

        {
            let mut session = self.session.write().await;
            let relay_uri = snapshot
                .uri
                .as_deref()
                .is_some_and(|uri| self.is_relay_url(uri));
            let uri_changed = !relay_uri && session.uri != snapshot.uri;
            let state_changed = session.state != snapshot.state
                || uri_changed
                || session.duration_secs != snapshot.duration_secs;
            let position_changed = (session.position_secs - snapshot.position_secs).abs()
                >= config::STATUS_POSITION_EPSILON_SECS;

            if state_changed || position_changed {
                session.state = snapshot.state;
                if uri_changed {
                    session.uri = snapshot.uri.clone();
                }
                // Prefer the DIDL-Lite title supplied by the controller; the
                // player's media-title can be a filename or stream URL.
                let snapshot_title_is_uri = snapshot.title.as_deref() == snapshot.uri.as_deref();
                if (uri_changed || session.title.is_none()) && !snapshot_title_is_uri {
                    session.title = snapshot.title;
                }
                session.duration_secs = snapshot.duration_secs;
                session.position_secs = snapshot.position_secs;
                session.speed = snapshot.speed;
                session.touch();
                events.push(DomainEvent::Session {
                    session: session.clone(),
                });
            }
        }

        if self.volume() != snapshot.volume || self.muted() != snapshot.muted {
            self.volume.store(snapshot.volume, Ordering::Relaxed);
            self.muted.store(snapshot.muted, Ordering::Relaxed);
            events.push(DomainEvent::Volume {
                volume: snapshot.volume,
                muted: snapshot.muted,
            });
        }

        if events.is_empty() {
            return false;
        }

        for event in &events {
            self.events.emit(event);
        }
        true
    }

    /// Whether transport commands should be forwarded to the player process.
    async fn controlled(&self) -> bool {
        self.session.read().await.target.is_some() && self.selection.read().await.controllable()
    }

    pub async fn is_browser_target(&self) -> bool {
        let session = self.session.read().await;
        if session.target.is_none() {
            return false;
        }
        self.selection.read().await.transport == crate::domain::PlayerTransport::Browser
    }

    async fn reload_internal_media(&self) {
        // Read the session first, then release it before calling `controlled`:
        // that helper takes the same read lock and would deadlock if a writer
        // is queued between the two acquisitions.
        let controllable = self.selection.read().await.controllable();
        let media = {
            let session = self.session.read().await;
            if session.target.is_none() || !controllable {
                return;
            }
            session
                .uri
                .clone()
                .map(|uri| (uri, session.title.clone(), session.position_secs))
        };
        let Some((uri, title, start_secs)) = media else {
            return;
        };
        let selection = self.selection.read().await.clone();
        let uri = self.media_uri(&uri, &selection);
        if let Err(error) = self
            .player()
            .await
            .load(&uri, title.as_deref(), start_secs)
            .await
        {
            tracing::warn!("unable to reload media into the replacement player: {error}");
        }
    }

    /// Hands the player either the original URI or the app's local relay,
    /// depending on the adapter's proxy setting.
    fn media_uri(&self, uri: &str, player: &PlayerAdapter) -> String {
        if !player.proxy {
            return uri.to_string();
        }
        if self.is_relay_url(uri) {
            return uri.to_string();
        }
        self.relay
            .as_ref()
            .and_then(|relay| relay.url_for(uri))
            .unwrap_or_else(|| uri.to_string())
    }

    fn is_relay_url(&self, uri: &str) -> bool {
        self.relay
            .as_ref()
            .is_some_and(|relay| relay.is_relay_url(uri))
    }

    async fn stop_internal_playback(&self) {
        if !self.controlled().await {
            return;
        }

        let player = self.player().await;
        if player
            .snapshot()
            .await
            .is_some_and(|snapshot| snapshot.state != TransportState::NoMedia)
        {
            let _ = player.stop().await;
        }
    }

    async fn clear_session(&self) {
        self.next_cast_generation();
        let event = {
            let mut session = self.session.write().await;
            *session = MediaSession::default();
            DomainEvent::Session {
                session: session.clone(),
            }
        };
        self.publish(event).await;
    }

    async fn update_session<F>(&self, update: F)
    where
        F: FnOnce(&mut MediaSession),
    {
        let event = {
            let mut session = self.session.write().await;
            update(&mut session);
            session.touch();
            DomainEvent::Session {
                session: session.clone(),
            }
        };
        self.publish(event).await;
    }

    async fn publish(&self, event: DomainEvent) {
        self.events.emit(&event);
    }
}

/// Whether installing `desired` needs a new player process. A rename keeps the
/// running process; executable, transport or args changes do not.
fn adapter_replaced(current: &PlayerAdapter, desired: &PlayerAdapter) -> bool {
    desired.executable != current.executable
        || desired.transport != current.transport
        || desired.args != current.args
}

fn active_or_first<'a>(adapters: &'a [PlayerAdapter], id: &str) -> Option<&'a PlayerAdapter> {
    adapters
        .iter()
        .find(|adapter| adapter.id == id && adapter.enabled)
        .or_else(|| adapters.iter().find(|adapter| adapter.enabled))
}

fn normalize_speed(speed: f64) -> f64 {
    if speed.is_finite() {
        speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED)
    } else {
        1.0
    }
}
