use std::fs;
use std::io;
use std::path::PathBuf;

use tauri::Manager;

use crate::application::ports::{SettingsStore, SettingsStoreError};
use crate::domain::Settings;

const SETTINGS_FILE: &str = "settings.json";

/// Device settings live next to the rest of the application data, not in the
/// webview. The backend can therefore start with the correct name, port and
/// player list even when no window is shown.
pub struct JsonSettingsStore {
    path: PathBuf,
}

impl JsonSettingsStore {
    pub fn new(app: &tauri::AppHandle) -> io::Result<Self> {
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|error| io::Error::other(error.to_string()))?;
        fs::create_dir_all(&dir)?;
        Ok(Self::at(dir.join(SETTINGS_FILE)))
    }

    fn at(path: PathBuf) -> Self {
        Self { path }
    }

    fn backup_path(&self) -> PathBuf {
        let mut backup = self.path.clone();
        backup.set_extension("json.bak");
        backup
    }

    fn move_corrupt_file_aside(&self) -> Result<(), SettingsStoreError> {
        let backup = self.backup_path();
        if let Err(error) = fs::rename(&self.path, &backup) {
            tracing::warn!(
                "unable to move corrupt settings file {} aside: {error}",
                self.path.display()
            );
            Err(SettingsStoreError::Io(format!(
                "unable to back up corrupt settings file: {error}"
            )))
        } else {
            tracing::warn!(
                "settings file was corrupt and has been moved to {}",
                backup.display()
            );
            Ok(())
        }
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load(&self) -> Result<Option<Settings>, SettingsStoreError> {
        tracing::debug!("loading settings from {}", self.path.display());
        match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
                Ok(settings) => {
                    tracing::debug!("settings loaded");
                    Ok(Some(settings))
                }
                Err(error) => {
                    tracing::warn!("unable to parse settings file: {error}");
                    self.move_corrupt_file_aside().map(|()| None)
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(SettingsStoreError::Io(error.to_string())),
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsStoreError> {
        tracing::debug!("saving settings to {}", self.path.display());
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| SettingsStoreError::Io(error.to_string()))?;
        }
        let bytes = serde_json::to_vec_pretty(settings)
            .map_err(|error| SettingsStoreError::Parse(error.to_string()))?;
        super::write_atomic(&self.path, &bytes)
            .map_err(|error| SettingsStoreError::Io(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> JsonSettingsStore {
        let dir = std::env::temp_dir().join(format!("lumacast-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        JsonSettingsStore::at(dir.join(SETTINGS_FILE))
    }

    #[test]
    fn missing_file_loads_as_none() {
        let store = temp_store();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn settings_round_trip() {
        let store = temp_store();
        let settings = Settings {
            friendly_name: "客厅".to_string(),
            http_port: 8765,
            auto_start: true,
            ..Settings::default()
        }
        .normalized();

        store.save(&settings).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.friendly_name, "客厅");
        assert_eq!(loaded.http_port, 8765);
        assert!(loaded.auto_start);

        let dir = store.path.parent().unwrap().to_path_buf();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_treated_as_missing() {
        let store = temp_store();
        fs::create_dir_all(store.path.parent().unwrap()).unwrap();
        fs::write(&store.path, b"{ not json").unwrap();

        assert!(store.load().unwrap().is_none());
        assert!(store.backup_path().exists());
        assert!(!store.path.exists());

        let dir = store.path.parent().unwrap().to_path_buf();
        let _ = fs::remove_dir_all(dir);
    }
}
