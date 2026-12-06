use std::sync::{Arc, Mutex};

use crate::application::ports::EventSink;
use crate::application::AppStatus;
use crate::config;
use crate::domain::{DomainEvent, MediaSession, PluginEventKind, TransportState};

use super::PluginManager;

struct LastState {
    session: MediaSession,
    volume: u8,
    muted: bool,
    device_running: bool,
}

/// Wraps the UI event sink and translates domain events into the coarser
/// lifecycle events external plugins subscribe to.
pub struct PluginEventSink {
    inner: Arc<dyn EventSink>,
    plugins: Arc<PluginManager>,
    last: Mutex<LastState>,
}

impl PluginEventSink {
    pub fn new(inner: Arc<dyn EventSink>, plugins: Arc<PluginManager>) -> Self {
        Self {
            inner,
            plugins,
            last: Mutex::new(LastState {
                session: MediaSession::default(),
                volume: config::DEFAULT_VOLUME,
                muted: false,
                device_running: false,
            }),
        }
    }
}

impl EventSink for PluginEventSink {
    fn emit(&self, event: &DomainEvent) {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        match event {
            DomainEvent::Session { session } => {
                if let Some(kind) = session_transition(&last.session, session) {
                    self.plugins.dispatch(
                        kind,
                        session,
                        last.volume,
                        last.muted,
                        last.device_running,
                    );
                }
                last.session = session.clone();
            }
            DomainEvent::Volume { volume, muted } => {
                if last.volume != *volume || last.muted != *muted {
                    last.volume = *volume;
                    last.muted = *muted;
                    self.plugins.dispatch(
                        PluginEventKind::VolumeChanged,
                        &last.session,
                        *volume,
                        *muted,
                        last.device_running,
                    );
                }
            }
            DomainEvent::Device { running, .. } => {
                if last.device_running != *running {
                    last.device_running = *running;
                    let kind = if *running {
                        PluginEventKind::DeviceStarted
                    } else {
                        PluginEventKind::DeviceStopped
                    };
                    self.plugins
                        .dispatch(kind, &last.session, last.volume, last.muted, *running);
                }
            }
        }
    }

    fn emit_status(&self, status: &AppStatus) {
        self.inner.emit_status(status);
    }
}

fn session_transition(previous: &MediaSession, next: &MediaSession) -> Option<PluginEventKind> {
    // A queued cast is not playing yet; emit lifecycle events only after the
    // user assigns a playback target.
    if previous.target.is_none() && next.target.is_none() {
        return None;
    }
    if previous.target.is_none() && next.target.is_some() && next.uri.is_some() {
        return Some(PluginEventKind::PlaybackStarted);
    }
    if next.target.is_some()
        && next
            .uri
            .as_deref()
            .is_some_and(|uri| previous.uri.as_deref() != Some(uri))
    {
        return Some(PluginEventKind::PlaybackStarted);
    }

    match (previous.state, next.state) {
        (TransportState::Playing, TransportState::Paused) => Some(PluginEventKind::PlaybackPaused),
        (TransportState::Paused, TransportState::Playing)
        | (TransportState::Stopped, TransportState::Playing) => {
            Some(PluginEventKind::PlaybackResumed)
        }
        (
            TransportState::Playing | TransportState::Paused | TransportState::Transitioning,
            TransportState::Stopped | TransportState::NoMedia,
        ) => Some(PluginEventKind::PlaybackStopped),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(uri: Option<&str>, state: TransportState) -> MediaSession {
        MediaSession {
            uri: uri.map(ToString::to_string),
            state,
            target: Some("mpv".to_string()),
            ..MediaSession::default()
        }
    }

    #[test]
    fn queued_cast_is_not_playback_started() {
        let previous = MediaSession::default();
        let pending = MediaSession {
            uri: Some("http://example.com/a.mp4".to_string()),
            state: TransportState::Paused,
            ..MediaSession::default()
        };
        assert_eq!(session_transition(&previous, &pending), None);

        let mut started = pending.clone();
        started.target = Some("mpv".to_string());
        started.state = TransportState::Playing;
        assert_eq!(
            session_transition(&pending, &started),
            Some(PluginEventKind::PlaybackStarted)
        );
    }

    #[test]
    fn new_uri_starts_playback() {
        let previous = session(None, TransportState::NoMedia);
        let next = session(Some("http://example.com/a.mp4"), TransportState::Playing);
        assert_eq!(
            session_transition(&previous, &next),
            Some(PluginEventKind::PlaybackStarted)
        );
    }

    #[test]
    fn state_changes_map_to_lifecycle_events() {
        let playing = session(Some("http://example.com/a.mp4"), TransportState::Playing);
        let paused = session(Some("http://example.com/a.mp4"), TransportState::Paused);
        let stopped = session(Some("http://example.com/a.mp4"), TransportState::Stopped);

        assert_eq!(
            session_transition(&playing, &paused),
            Some(PluginEventKind::PlaybackPaused)
        );
        assert_eq!(
            session_transition(&paused, &playing),
            Some(PluginEventKind::PlaybackResumed)
        );
        assert_eq!(
            session_transition(&playing, &stopped),
            Some(PluginEventKind::PlaybackStopped)
        );
        assert_eq!(
            session_transition(&stopped, &playing),
            Some(PluginEventKind::PlaybackResumed)
        );
    }

    #[test]
    fn position_only_updates_do_not_emit() {
        let mut previous = session(Some("http://example.com/a.mp4"), TransportState::Playing);
        let mut next = previous.clone();
        next.position_secs = 12.5;
        previous.position_secs = 10.0;
        assert_eq!(session_transition(&previous, &next), None);
    }

    #[test]
    fn same_uri_does_not_restart() {
        let previous = session(Some("http://example.com/a.mp4"), TransportState::Playing);
        let next = session(Some("http://example.com/a.mp4"), TransportState::Playing);
        assert_eq!(session_transition(&previous, &next), None);
    }
}
