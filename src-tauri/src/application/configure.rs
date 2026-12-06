use std::sync::Arc;

use thiserror::Error;

use crate::domain::Settings;

use super::dto::AppStatus;
use super::ports::{Autostart, DeviceHost, GlobalShortcut, SettingsStore, SettingsStoreError};
use super::runtime::Runtime;

#[derive(Debug, Error)]
pub enum ConfigureError {
    #[error("failed to persist settings: {0}")]
    Persist(#[from] SettingsStoreError),
    #[error("failed to start the renderer: {0}")]
    Device(String),
    #[error("快捷键 {0} 无法注册，可能已被其他应用占用")]
    Shortcut(String),
    #[error("无法更新开机自启动：{0}")]
    Autostart(String),
}

/// Applies a full device configuration: persist it, reconcile runtime state,
/// update the OS autostart registration, and restart the renderer when the
/// listening port changed.
///
/// Window visibility is intentionally not part of this use case; the desktop
/// presentation layer decides how settings changes affect its windows.
pub struct ConfigureDevice {
    runtime: Arc<Runtime>,
    store: Arc<dyn SettingsStore>,
    autostart: Arc<dyn Autostart>,
    device: Arc<dyn DeviceHost>,
    shortcuts: Arc<dyn GlobalShortcut>,
}

impl ConfigureDevice {
    pub fn new(
        runtime: Arc<Runtime>,
        store: Arc<dyn SettingsStore>,
        autostart: Arc<dyn Autostart>,
        device: Arc<dyn DeviceHost>,
        shortcuts: Arc<dyn GlobalShortcut>,
    ) -> Self {
        Self {
            runtime,
            store,
            autostart,
            device,
            shortcuts,
        }
    }

    pub async fn execute(&self, settings: Settings) -> Result<AppStatus, ConfigureError> {
        let normalized = settings.normalized();
        let previous = self.runtime.settings().await;
        tracing::info!(
            "applying device settings: port={}, autostart={}",
            normalized.http_port,
            normalized.auto_start
        );

        // 快捷键先注册再落盘：注册失败时适配器会恢复旧组合，设置也不会被写坏。
        let shortcut_changed = previous.show_shortcut != normalized.show_shortcut;
        if shortcut_changed {
            self.shortcuts
                .bind(&normalized.show_shortcut)
                .map_err(ConfigureError::Shortcut)?;
        }

        if let Err(error) = self.store.save(&normalized) {
            if shortcut_changed {
                if let Err(rollback) = self.shortcuts.bind(&previous.show_shortcut) {
                    tracing::error!(
                        "unable to restore shortcut {} after failed save: {rollback}",
                        previous.show_shortcut
                    );
                }
            }
            return Err(ConfigureError::Persist(error));
        }
        self.runtime.apply_settings(normalized.clone()).await;

        if previous.auto_start != normalized.auto_start {
            if let Err(error) = self.autostart.set_enabled(normalized.auto_start) {
                // 自启动是用户可见的设置项，失败必须回滚而不是静默成功，
                // 否则界面显示已开启、重启后却不会自启。
                tracing::warn!("unable to update autostart, rolling back: {error}");
                if let Err(rollback) = self.store.save(&previous) {
                    tracing::error!(
                        "unable to restore settings after autostart failure: {rollback}"
                    );
                }
                self.runtime.apply_settings(previous.clone()).await;
                if shortcut_changed {
                    if let Err(rollback) = self.shortcuts.bind(&previous.show_shortcut) {
                        tracing::error!(
                            "unable to restore shortcut {} after autostart failure: {rollback}",
                            previous.show_shortcut
                        );
                    }
                }
                return Err(ConfigureError::Autostart(error));
            }
        }

        let port_changed = previous.http_port != normalized.http_port;
        if port_changed && self.device.is_running().await {
            tracing::info!(
                "restarting renderer for port change: {} -> {}",
                previous.http_port,
                normalized.http_port
            );
            self.device
                .restart()
                .await
                .map_err(ConfigureError::Device)?;
        }
        if !self.device.is_running().await {
            self.device.start().await.map_err(ConfigureError::Device)?;
        }

        Ok(self.runtime.status().await)
    }
}
