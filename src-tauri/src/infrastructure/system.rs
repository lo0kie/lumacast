use std::sync::{Arc, Mutex};

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState as HotKeyState};

use crate::application::ports::{Autostart, ExternalLauncher, GlobalShortcut};

pub struct TauriAutostart {
    app: AppHandle,
}

impl TauriAutostart {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Autostart for TauriAutostart {
    fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let manager = self.app.autolaunch();
        let result = if enabled {
            manager.enable()
        } else {
            manager.disable()
        };
        result.map_err(|error| error.to_string())
    }
}

pub struct TauriExternalLauncher {
    app: AppHandle,
}

impl TauriExternalLauncher {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl ExternalLauncher for TauriExternalLauncher {
    fn open(&self, target: &str) -> Result<(), String> {
        use tauri_plugin_opener::OpenerExt;

        // The opener plugin picks the platform handler (explorer/open/xdg-open)
        // and detaches the child, so no console window is attached on Windows.
        let is_url = target.contains("://") || target.starts_with("file:");
        let result = if is_url {
            self.app.opener().open_url(target, None::<&str>)
        } else {
            self.app.opener().open_path(target, None::<&str>)
        };
        result.map_err(|error| format!("无法用系统默认程序打开：{error}"))
    }
}

/// 全局快捷键的桌面实现。
///
/// 只保存“最后一次成功注册”的组合；注册失败时会尝试恢复它，避免用户改键
/// 失败后连原来的入口也一起丢掉。
pub struct TauriGlobalShortcut {
    app: AppHandle,
    state: Mutex<Registration>,
    on_trigger: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct Registration {
    /// 最后一次成功注册的组合，用于失败回滚与恢复。
    active: Option<String>,
    /// 录制期间主动释放；保留组合以便恢复。
    suspended: bool,
}

impl TauriGlobalShortcut {
    pub fn new(app: AppHandle, on_trigger: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            app,
            state: Mutex::new(Registration::default()),
            on_trigger,
        }
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, Registration> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn register(&self, shortcut: &str) -> Result<(), String> {
        let callback = self.on_trigger.clone();
        self.app
            .global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                // 只响应按下，否则松开时会再触发一次，窗口闪两下。
                if event.state == HotKeyState::Pressed {
                    callback();
                }
            })
            .map_err(|error| error.to_string())
    }

    fn unregister(&self, shortcut: &str) {
        if let Err(error) = self.app.global_shortcut().unregister(shortcut) {
            tracing::debug!("unable to unregister shortcut {shortcut}: {error}");
        }
    }
}

impl GlobalShortcut for TauriGlobalShortcut {
    fn bind(&self, shortcut: &str) -> Result<(), String> {
        let normalized = crate::domain::normalize_shortcut(shortcut)
            .ok_or_else(|| format!("invalid shortcut: {shortcut}"))?;
        let mut state = self.lock_state();
        let previous = state.active.take();
        if let Some(previous) = previous.as_ref() {
            self.unregister(previous);
        }

        match self.register(&normalized) {
            Ok(()) => {
                state.active = Some(normalized);
                state.suspended = false;
                Ok(())
            }
            Err(error) => {
                if let Some(previous) = previous {
                    if self.register(&previous).is_ok() {
                        state.active = Some(previous);
                        state.suspended = false;
                    }
                }
                Err(error)
            }
        }
    }

    fn suspend(&self) -> Result<(), String> {
        let mut state = self.lock_state();
        if state.suspended {
            return Ok(());
        }
        if let Some(shortcut) = state.active.as_deref() {
            self.unregister(shortcut);
            state.suspended = true;
        }
        Ok(())
    }

    fn resume(&self) -> Result<(), String> {
        let mut state = self.lock_state();
        if !state.suspended {
            return Ok(());
        }
        if let Some(shortcut) = state.active.as_deref() {
            self.register(shortcut)?;
            state.suspended = false;
        }
        Ok(())
    }
}
