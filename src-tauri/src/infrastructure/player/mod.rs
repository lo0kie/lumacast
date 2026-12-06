mod child;
mod launch;
mod mock;
mod mpv;
mod plugin;
mod vlc;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

pub use launch::LaunchPlayer;
pub use mock::MockPlayer;
pub use mpv::MpvPlayer;
pub use plugin::PluginPlayerProcess;
pub use vlc::VlcPlayer;

use crate::application::ports::{MediaPlayer, MediaPlayerFactory};
#[cfg(not(lumacast_lite))]
use crate::config;
use crate::domain::{PlayerAdapter, PlayerTransport};
use crate::platform;

pub struct DefaultPlayerFactory {
    #[cfg_attr(lumacast_lite, allow(dead_code))]
    builtin_mpv: Option<PathBuf>,
}

impl DefaultPlayerFactory {
    pub fn new(builtin_mpv: Option<PathBuf>) -> Self {
        Self { builtin_mpv }
    }

    fn is_bundled_mpv(&self, player: &PlayerAdapter) -> bool {
        #[cfg(not(lumacast_lite))]
        {
            player.id == config::BUILTIN_MPV_ADAPTER_ID && self.builtin_mpv.is_some()
        }
        #[cfg(lumacast_lite)]
        {
            let _ = player;
            false
        }
    }

    /// Resolves the executable an adapter should launch. A plugin player's
    /// entry is already resolved into `executable`.
    fn executable(&self, player: &PlayerAdapter) -> Option<String> {
        #[cfg(not(lumacast_lite))]
        if player.id == config::BUILTIN_MPV_ADAPTER_ID {
            if let Some(path) = &self.builtin_mpv {
                return Some(path.display().to_string());
            }
        }
        let executable = player.executable.trim();
        if executable.is_empty() {
            None
        } else {
            Some(executable.to_string())
        }
    }
}

#[async_trait]
impl MediaPlayerFactory for DefaultPlayerFactory {
    fn create(&self, player: &PlayerAdapter) -> Arc<dyn MediaPlayer> {
        if std::env::var_os("LUMACAST_MOCK_PLAYER").is_some() {
            return Arc::new(MockPlayer::new());
        }

        let executable = self.executable(player).unwrap_or_default();
        match player.transport {
            PlayerTransport::MpvIpc => Arc::new(MpvPlayer::new(
                &executable,
                self.is_bundled_mpv(player),
                player.args.clone(),
            )),
            PlayerTransport::VlcHttp => Arc::new(VlcPlayer::new(&executable, player.args.clone())),
            PlayerTransport::Launch => {
                Arc::new(LaunchPlayer::new(&executable, player.args.clone()))
            }
            PlayerTransport::Plugin => Arc::new(PluginPlayerProcess::new(
                Path::new(&executable),
                player.args.clone(),
                player.capabilities.clone(),
            )),
            // The browser receiver has no process of its own; playback never
            // asks the factory for one, but a launch-only placeholder keeps
            // the match total.
            PlayerTransport::Browser => {
                Arc::new(LaunchPlayer::new(&executable, player.args.clone()))
            }
        }
    }

    fn probe(&self, player: &PlayerAdapter) -> bool {
        if std::env::var_os("LUMACAST_MOCK_PLAYER").is_some() {
            return true;
        }
        match player.transport {
            PlayerTransport::Browser => true,
            _ => self
                .executable(player)
                .is_some_and(|path| platform::resolve_executable(&path)),
        }
    }
}

/// Resolves the mpv payload shipped with the full desktop bundle. Dev builds
/// fall back to the repository resources so `tauri dev` works before packaging.
#[cfg(not(lumacast_lite))]
pub fn resolve_builtin_mpv(resource_dir: Option<&Path>) -> Option<PathBuf> {
    let executable = platform::bundled_executable_name();
    let mut candidates = Vec::new();

    if let Some(path) = std::env::var_os("LUMACAST_MPV_PATH") {
        let path = PathBuf::from(path);
        candidates.push(if path.is_dir() {
            path.join(executable)
        } else {
            path
        });
    }

    if let Some(resource_dir) = resource_dir {
        candidates.push(resource_dir.join(config::BUNDLED_MPV_DIR).join(executable));
    }

    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            candidates.push(dir.join(config::BUNDLED_MPV_DIR).join(executable));
            candidates.push(
                dir.join("resources")
                    .join(config::BUNDLED_MPV_DIR)
                    .join(executable),
            );
        }
    }

    #[cfg(debug_assertions)]
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join(config::BUNDLED_MPV_DIR)
            .join(executable),
    );

    candidates.into_iter().find(|path| path.is_file())
}
