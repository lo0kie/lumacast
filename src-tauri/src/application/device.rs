use tokio::sync::RwLock;

/// Network-facing facts about the running renderer. Kept separate from
/// playback and from persisted settings.
#[derive(Debug, Clone, Default)]
pub struct DeviceRuntime {
    pub running: bool,
    pub address: Option<String>,
    pub port: u16,
    pub interfaces: Vec<String>,
    pub player_available: bool,
    pub player_error: Option<String>,
}

pub struct DeviceState {
    inner: RwLock<DeviceRuntime>,
}

impl DeviceState {
    pub fn new(port: u16) -> Self {
        Self {
            inner: RwLock::new(DeviceRuntime {
                port,
                ..DeviceRuntime::default()
            }),
        }
    }

    pub async fn snapshot(&self) -> DeviceRuntime {
        self.inner.read().await.clone()
    }

    pub async fn replace(&self, device: DeviceRuntime) {
        *self.inner.write().await = device;
    }

    pub async fn set_player_health(&self, available: bool, error: Option<String>) {
        let mut device = self.inner.write().await;
        device.player_available = available;
        device.player_error = error;
    }
}
