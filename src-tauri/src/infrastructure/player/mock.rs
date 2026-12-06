use std::time::Instant;

use async_trait::async_trait;
use tokio::sync::Mutex;

use crate::application::ports::{MediaPlayer, PlayerSnapshot};
use crate::config;
use crate::domain::TransportState;
use crate::error::PlayerError;

use super::child::lock_or_recover;

struct MockState {
    snapshot: PlayerSnapshot,
    last_tick: Option<Instant>,
}

pub struct MockPlayer {
    state: Mutex<MockState>,
}

impl MockPlayer {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MockState {
                snapshot: PlayerSnapshot::default(),
                last_tick: None,
            }),
        }
    }
}

impl Default for MockPlayer {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MediaPlayer for MockPlayer {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        start_secs: f64,
    ) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot = PlayerSnapshot {
            state: TransportState::Playing,
            uri: Some(uri.to_string()),
            title: title.map(ToString::to_string),
            duration_secs: Some(config::MOCK_MEDIA_DURATION_SECS),
            position_secs: start_secs.max(0.0),
            speed: 1.0,
            volume: state.snapshot.volume,
            muted: state.snapshot.muted,
        };
        state.last_tick = Some(Instant::now());
        Ok(())
    }

    async fn play(&self) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.state = TransportState::Playing;
        state.last_tick = Some(Instant::now());
        Ok(())
    }

    async fn pause(&self) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.state = TransportState::Paused;
        state.last_tick = None;
        Ok(())
    }

    async fn stop(&self) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.state = TransportState::Stopped;
        state.snapshot.position_secs = 0.0;
        state.last_tick = None;
        Ok(())
    }

    async fn seek(&self, position_secs: f64) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.position_secs = position_secs.max(0.0);
        state.last_tick = Some(Instant::now());
        Ok(())
    }

    async fn set_volume(&self, volume: u8) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.volume = volume.min(config::MAX_VOLUME);
        Ok(())
    }

    async fn set_mute(&self, muted: bool) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.muted = muted;
        Ok(())
    }

    async fn set_speed(&self, speed: f64) -> Result<(), PlayerError> {
        let mut state = lock_or_recover(&self.state).await;
        state.snapshot.speed = speed.clamp(config::MIN_PLAYBACK_SPEED, config::MAX_PLAYBACK_SPEED);
        Ok(())
    }

    async fn snapshot(&self) -> Option<PlayerSnapshot> {
        let mut state = lock_or_recover(&self.state).await;
        if state.snapshot.state == TransportState::Playing {
            if let Some(last_tick) = state.last_tick {
                let elapsed = last_tick.elapsed().as_secs_f64();
                state.snapshot.position_secs += elapsed;
                state.last_tick = Some(Instant::now());
            }
            if let Some(duration) = state.snapshot.duration_secs {
                if state.snapshot.position_secs >= duration {
                    state.snapshot.position_secs = duration;
                    state.snapshot.state = TransportState::Paused;
                    state.last_tick = None;
                }
            }
        }
        Some(state.snapshot.clone())
    }

    async fn available(&self) -> bool {
        true
    }
}
