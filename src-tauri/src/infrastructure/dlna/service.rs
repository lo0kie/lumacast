use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

use crate::application::assets::ReceiverAssets;
use crate::application::ports::{DeviceHost, ExternalLauncher};
use crate::application::{DeviceRuntime, Runtime};
use crate::config;
use crate::infrastructure::net;

use super::gena::GenaHub;
use super::media;
use super::relay::StreamRelay;
use super::ssdp::SsdpServer;
use super::{http, DlnaContext};

struct RunningDevice {
    shutdown: CancellationToken,
    ssdp: Option<SsdpServer>,
    gena_task: JoinHandle<()>,
    http_task: JoinHandle<()>,
}

static BOOT_SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// UPnP 1.1 的 `BOOTID.UPNP.ORG` 只在设备重启后变化。Unix 秒 + 进程内
/// 单调计数，保证同一秒内多次启动也能得到不同的值。
fn next_boot_id() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as u32)
        .unwrap_or(0);
    let sequence = BOOT_SEQUENCE.fetch_add(1, Ordering::Relaxed) & 0xff;
    seconds.wrapping_mul(256).wrapping_add(sequence).max(1)
}

pub struct DlnaService {
    runtime: Arc<Runtime>,
    assets: Arc<dyn ReceiverAssets>,
    relay: Arc<StreamRelay>,
    launcher: Arc<dyn ExternalLauncher>,
    running: Mutex<Option<RunningDevice>>,
}

impl DlnaService {
    pub fn new(
        runtime: Arc<Runtime>,
        assets: Arc<dyn ReceiverAssets>,
        relay: Arc<StreamRelay>,
        launcher: Arc<dyn ExternalLauncher>,
    ) -> Self {
        Self {
            runtime,
            assets,
            relay,
            launcher,
            running: Mutex::new(None),
        }
    }

    /// 把设备运行态写回 `Runtime`。`running` / `address` / `port` /
    /// `interfaces` 由调用方给出，播放器可用性始终沿用当前状态。
    async fn set_device_state(
        &self,
        running: bool,
        address: Option<String>,
        port: u16,
        interfaces: Vec<String>,
    ) {
        let current = self.runtime.status().await;
        self.runtime
            .set_device(DeviceRuntime {
                running,
                address,
                port,
                interfaces,
                player_available: current.player_available,
                player_error: current.player_error,
            })
            .await;
    }

    pub async fn start(&self) -> Result<(), String> {
        let mut running = self.running.lock().await;
        if running.is_some() {
            return Ok(());
        }

        let settings = self.runtime.settings().await;
        let requested_port = settings.http_port;
        let listener = match TcpListener::bind((Ipv4Addr::UNSPECIFIED, requested_port)).await {
            Ok(listener) => listener,
            Err(error) if requested_port != 0 => {
                warn!("HTTP port {requested_port} unavailable ({error}); using a random port");
                TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))
                    .await
                    .map_err(|error| error.to_string())?
            }
            Err(error) => return Err(error.to_string()),
        };
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let local_ip = net::primary_ipv4().unwrap_or(Ipv4Addr::LOCALHOST);
        let interfaces = net::interface_names();
        let boot_id = next_boot_id();
        debug!(
            "DLNA context ready: udn={}, boot_id={boot_id}, interfaces={interfaces:?}",
            self.runtime.udn()
        );
        let gena = Arc::new(GenaHub::new());
        let shutdown = CancellationToken::new();

        self.relay.set_port(port);
        media::set_local_http_port(port);
        let ctx = Arc::new(DlnaContext {
            runtime: self.runtime.clone(),
            udn: self.runtime.udn().to_string(),
            boot_id,
            port,
            local_ip,
            gena: gena.clone(),
            relay: self.relay.clone(),
            launcher: self.launcher.clone(),
            receiver_seen: std::sync::Mutex::new(None),
        });

        let router = http::router(ctx.clone(), self.assets.clone());
        let http_shutdown = shutdown.clone();
        let http_task = tokio::spawn(async move {
            let server = axum::serve(listener, router).with_graceful_shutdown(async move {
                http_shutdown.cancelled().await;
            });
            if let Err(error) = server.await {
                error!("DLNA HTTP server stopped: {error}");
            }
        });

        let ssdp_server = match SsdpServer::start(ctx).await {
            Ok(server) => Some(server),
            Err(error) => {
                warn!("SSDP discovery unavailable: {error}");
                None
            }
        };

        let gena_shutdown = shutdown.child_token();
        let gena_task = {
            let runtime = self.runtime.clone();
            let gena = gena.clone();
            tokio::spawn(async move {
                let mut interval =
                    tokio::time::interval(Duration::from_secs(config::GENA_NOTIFY_INTERVAL_SECS));
                loop {
                    tokio::select! {
                        _ = gena_shutdown.cancelled() => break,
                        _ = interval.tick() => gena.notify(&runtime).await,
                    }
                }
            })
        };

        self.set_device_state(true, Some(local_ip.to_string()), port, interfaces)
            .await;

        *running = Some(RunningDevice {
            shutdown,
            ssdp: ssdp_server,
            gena_task,
            http_task,
        });

        info!("DLNA renderer listening on {local_ip}:{port}");
        Ok(())
    }

    pub async fn stop(&self) {
        let running = self.running.lock().await.take();
        let Some(running) = running else {
            return;
        };

        let RunningDevice {
            shutdown,
            ssdp,
            gena_task,
            mut http_task,
        } = running;

        shutdown.cancel();
        self.relay.set_port(0);
        media::set_local_http_port(0);
        if let Some(ssdp) = ssdp {
            ssdp.stop().await;
        }
        gena_task.abort();
        // Wait for axum to release the listener before a restart binds the
        // configured port again. A stuck connection must not block shutdown
        // forever, so abort after a short grace period.
        if tokio::time::timeout(Duration::from_secs(2), &mut http_task)
            .await
            .is_err()
        {
            http_task.abort();
            let _ = http_task.await;
        }

        self.set_device_state(false, None, 0, Vec::new()).await;
        info!("DLNA renderer stopped");
    }

    pub async fn restart(&self) -> Result<(), String> {
        self.stop().await;
        self.start().await
    }

    pub async fn is_running(&self) -> bool {
        self.running.lock().await.is_some()
    }
}

#[async_trait::async_trait]
impl DeviceHost for DlnaService {
    async fn is_running(&self) -> bool {
        DlnaService::is_running(self).await
    }

    async fn start(&self) -> Result<(), String> {
        DlnaService::start(self).await
    }

    async fn restart(&self) -> Result<(), String> {
        DlnaService::restart(self).await
    }
}
