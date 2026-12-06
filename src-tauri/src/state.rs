use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tracing::{error, info, warn};

use crate::application::ports::{
    DeviceHost, ExternalLauncher, GlobalShortcut, PlayerSettings, PluginCatalog, PluginFiles,
    SettingsStore as SettingsStorePort,
};
use crate::application::{ConfigureDevice, Runtime};
use crate::config;
use crate::domain::Settings;
use crate::infrastructure::assets::EmbeddedReceiverAssets;
use crate::infrastructure::dlna::{DlnaService, StreamRelay};
use crate::infrastructure::events::TauriEventSink;
#[cfg(not(lumacast_lite))]
use crate::infrastructure::player::resolve_builtin_mpv;
use crate::infrastructure::player::DefaultPlayerFactory;
use crate::infrastructure::plugins::{PluginEventSink, PluginManager};
use crate::infrastructure::storage::settings::JsonSettingsStore;
use crate::infrastructure::storage::udn;
use crate::infrastructure::system::{TauriAutostart, TauriExternalLauncher, TauriGlobalShortcut};

pub struct AppState {
    pub runtime: Arc<Runtime>,
    pub plugins: Arc<dyn PluginCatalog>,
    pub plugin_files: Arc<dyn PluginFiles>,
    pub player_settings: Arc<dyn PlayerSettings>,
    pub configure: Arc<ConfigureDevice>,
    pub device: Arc<dyn DeviceHost>,
    pub launcher: Arc<dyn ExternalLauncher>,
    pub shortcuts: Arc<dyn GlobalShortcut>,
}

pub fn bootstrap(app: &AppHandle) -> Result<Settings, Box<dyn std::error::Error>> {
    let udn = udn::load_or_create(app)?;
    let launcher: Arc<dyn ExternalLauncher> = Arc::new(TauriExternalLauncher::new(app.clone()));
    let plugin_manager =
        Arc::new(PluginManager::new(app, launcher.clone()).map_err(std::io::Error::other)?);
    let events = Arc::new(PluginEventSink::new(
        Arc::new(TauriEventSink::new(app.clone())),
        plugin_manager.clone(),
    ));
    let plugins: Arc<dyn PluginCatalog> = plugin_manager.clone();
    let plugin_files: Arc<dyn PluginFiles> = plugin_manager.clone();
    let player_settings: Arc<dyn PlayerSettings> = plugin_manager.clone();

    let settings_store = Arc::new(JsonSettingsStore::new(app)?);
    let (settings, should_persist) = load_initial_settings(settings_store.as_ref());
    info!(
        "settings loaded: port={}, autostart={}, start_minimized={}, close_to_tray={}",
        settings.http_port, settings.auto_start, settings.start_minimized, settings.close_to_tray
    );
    // Persist only a genuinely missing file. A transient read error must not
    // replace the user's existing settings with defaults.
    if should_persist {
        if let Err(error) = settings_store.save(&settings) {
            warn!("unable to persist initial device settings: {error}");
        }
    }

    let relay = Arc::new(StreamRelay::new());
    #[cfg(not(lumacast_lite))]
    let builtin_mpv = {
        let resolved = resolve_builtin_mpv(app.path().resource_dir().ok().as_deref());
        if resolved.is_none() {
            warn!("bundled mpv payload was not found");
        }
        resolved
    };
    #[cfg(lumacast_lite)]
    let builtin_mpv = None;
    let runtime = Arc::new(Runtime::with_relay(
        settings.clone(),
        Arc::new(DefaultPlayerFactory::new(builtin_mpv)),
        events,
        udn,
        Some(relay.clone()),
    ));
    let dlna = Arc::new(DlnaService::new(
        runtime.clone(),
        Arc::new(EmbeddedReceiverAssets),
        relay,
        launcher.clone(),
    ));
    let shortcuts: Arc<dyn GlobalShortcut> = Arc::new(TauriGlobalShortcut::new(app.clone(), {
        let app = app.clone();
        Arc::new(move || crate::interfaces::window::toggle_main_window(&app))
    }));
    let configure = Arc::new(ConfigureDevice::new(
        runtime.clone(),
        settings_store,
        Arc::new(TauriAutostart::new(app.clone())),
        dlna.clone(),
        shortcuts.clone(),
    ));

    info!(
        "device initialized: name={}, udn={}, port={}",
        settings.friendly_name,
        runtime.udn(),
        settings.http_port
    );

    app.manage(AppState {
        runtime: runtime.clone(),
        plugins: plugins.clone(),
        plugin_files: plugin_files.clone(),
        player_settings: player_settings.clone(),
        configure,
        device: dlna.clone(),
        launcher,
        shortcuts,
    });

    let dlna_task = dlna.clone();
    tauri::async_runtime::spawn(async move {
        // Plugin-contributed players and the built-in switches must be in the
        // catalog before the first status is published.
        let plugin_players = crate::domain::catalog_plugins(plugins.players().await);
        runtime.registry().set_plugins(plugin_players).await;
        runtime
            .registry()
            .set_builtin_disabled(player_settings.disabled().await)
            .await;
        if let Err(error) = dlna_task.start().await {
            error!("unable to start DLNA renderer: {error}");
        }
        runtime.refresh_players().await;
        runtime.check_player().await;
        let status = runtime.status().await;
        info!(
            "background services started: address={:?}, port={}, player_available={}",
            status.device.address, status.device.port, status.player_available
        );

        loop {
            runtime.refresh_from_player().await;
            tokio::time::sleep(Duration::from_millis(config::MONITOR_INTERVAL_MS)).await;
        }
    });

    Ok(settings)
}

fn load_initial_settings(store: &dyn SettingsStorePort) -> (Settings, bool) {
    match store.load() {
        Ok(Some(settings)) => (settings.normalized(), false),
        Ok(None) => (Settings::default().normalized(), true),
        Err(error) => {
            error!("unable to load device settings; keeping them in memory only: {error}");
            (Settings::default().normalized(), false)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::SettingsStoreError;

    struct FakeStore {
        loaded: Result<Option<Settings>, SettingsStoreError>,
        saved: Mutex<usize>,
    }

    impl SettingsStorePort for FakeStore {
        fn load(&self) -> Result<Option<Settings>, SettingsStoreError> {
            match &self.loaded {
                Ok(settings) => Ok(settings.clone()),
                Err(SettingsStoreError::Io(message)) => {
                    Err(SettingsStoreError::Io(message.clone()))
                }
                Err(SettingsStoreError::Parse(message)) => {
                    Err(SettingsStoreError::Parse(message.clone()))
                }
            }
        }

        fn save(&self, _settings: &Settings) -> Result<(), SettingsStoreError> {
            *self.saved.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[test]
    fn missing_file_uses_defaults_and_persists_them() {
        let store = FakeStore {
            loaded: Ok(None),
            saved: Mutex::new(0),
        };
        let (settings, should_persist) = load_initial_settings(&store);

        assert_eq!(settings.friendly_name, config::DEFAULT_FRIENDLY_NAME);
        assert!(should_persist);
    }

    #[test]
    fn transient_io_error_never_schedules_an_overwrite() {
        let store = FakeStore {
            loaded: Err(SettingsStoreError::Io("sharing violation".to_string())),
            saved: Mutex::new(0),
        };
        let (settings, should_persist) = load_initial_settings(&store);

        assert_eq!(settings.friendly_name, config::DEFAULT_FRIENDLY_NAME);
        assert!(!should_persist);
    }

    #[test]
    fn loaded_settings_are_not_rewritten_on_startup() {
        let store = FakeStore {
            loaded: Ok(Some(Settings {
                friendly_name: "客厅".to_string(),
                ..Settings::default()
            })),
            saved: Mutex::new(0),
        };
        let (settings, should_persist) = load_initial_settings(&store);

        assert_eq!(settings.friendly_name, "客厅");
        assert!(!should_persist);
    }
}
