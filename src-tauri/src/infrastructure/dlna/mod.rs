mod description;
mod gena;
mod http;
mod media;
mod receiver;
mod relay;
mod scpd;
mod service;
mod soap;
mod ssdp;
mod util;

pub use relay::StreamRelay;
pub use service::DlnaService;

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::application::ports::ExternalLauncher;
use crate::application::Runtime;
use crate::config;

pub struct DlnaContext {
    pub runtime: Arc<Runtime>,
    pub udn: String,
    /// 本次启动的 BOOTID，每重新启动一次设备服务就换一个值。
    /// 控制端靠它识别「设备重启了」，从而丢掉旧缓存重新拉描述。
    pub boot_id: u32,
    pub port: u16,
    pub local_ip: Ipv4Addr,
    pub gena: Arc<gena::GenaHub>,
    pub relay: Arc<StreamRelay>,
    /// 打开接收页所属的平台启动器。新的投屏沿用浏览器目标、而接收页已经
    /// 不在时，用它把页面重新拉起来。
    pub launcher: Arc<dyn ExternalLauncher>,
    /// 接收页最后一次心跳的时间；页面轮询状态、回报进度或关闭时更新。
    receiver_seen: Mutex<Option<Instant>>,
}

impl DlnaContext {
    /// 接收页仍在前台轮询（或刚打开）。
    pub fn mark_receiver_active(&self) {
        *util::lock_unpoisoned(&self.receiver_seen) = Some(Instant::now());
    }

    /// 接收页关闭时立即失效，让下一次投屏马上重新打开页面。
    pub fn receiver_left(&self) {
        *util::lock_unpoisoned(&self.receiver_seen) = None;
    }

    pub fn receiver_active(&self) -> bool {
        let seen = *util::lock_unpoisoned(&self.receiver_seen);
        seen.is_some_and(|at| {
            at.elapsed() < Duration::from_secs(config::RECEIVER_PRESENCE_TTL_SECS)
        })
    }

    /// 新的投屏继续交给浏览器接收页时，如果页面已经关了（或从未打开），
    /// 重新打开它。否则播放只会落在会话状态里，屏幕上什么都不会发生。
    pub async fn present_receiver_page(&self) {
        if self.receiver_active() || !self.runtime.is_browser_target().await {
            return;
        }

        let url = format!(
            "http://{}:{}{}",
            self.local_ip,
            self.port,
            config::RECEIVER_PAGE_PATH
        );
        tracing::info!("reopening browser receiver for a new cast: {url}");
        if let Err(error) = self.launcher.open(&url) {
            tracing::warn!("unable to open browser receiver: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;
    use crate::application::ports::{EventSink, ExternalLauncher, MediaPlayer, MediaPlayerFactory};
    use crate::application::AppStatus;
    use crate::domain::{DomainEvent, PlayerAdapter, PlayerTransport, PluginPlayer, Settings};
    use crate::infrastructure::player::MockPlayer;

    struct NullSink;

    impl EventSink for NullSink {
        fn emit(&self, _event: &DomainEvent) {}
        fn emit_status(&self, _status: &AppStatus) {}
    }

    struct MockFactory;

    #[async_trait]
    impl MediaPlayerFactory for MockFactory {
        fn create(&self, _player: &PlayerAdapter) -> Arc<dyn MediaPlayer> {
            Arc::new(MockPlayer::new())
        }

        fn probe(&self, _player: &PlayerAdapter) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct RecordingLauncher {
        opened: Mutex<Vec<String>>,
    }

    impl ExternalLauncher for RecordingLauncher {
        fn open(&self, target: &str) -> Result<(), String> {
            util::lock_unpoisoned(&self.opened).push(target.to_string());
            Ok(())
        }
    }

    fn context(launcher: Arc<RecordingLauncher>) -> Arc<DlnaContext> {
        let runtime = Arc::new(Runtime::new(
            Settings::default(),
            Arc::new(MockFactory),
            Arc::new(NullSink),
            "uuid:test".to_string(),
        ));
        Arc::new(DlnaContext {
            runtime,
            udn: "uuid:test".to_string(),
            boot_id: 1,
            port: 38080,
            local_ip: Ipv4Addr::new(192, 168, 0, 101),
            gena: Arc::new(gena::GenaHub::new()),
            relay: Arc::new(StreamRelay::new()),
            launcher,
            receiver_seen: Mutex::new(None),
        })
    }

    async fn cast_to(ctx: &DlnaContext, adapter_id: &str) {
        ctx.runtime
            .set_media("http://example.com/a.mp4".to_string(), None, None)
            .await
            .unwrap();
        ctx.runtime
            .select_cast(Some(adapter_id.to_string()))
            .await
            .unwrap();
    }

    fn opened(launcher: &RecordingLauncher) -> Vec<String> {
        util::lock_unpoisoned(&launcher.opened).clone()
    }

    #[tokio::test]
    async fn a_browser_cast_reopens_the_receiver_page_when_it_is_closed() {
        let launcher = Arc::new(RecordingLauncher::default());
        let ctx = context(launcher.clone());
        cast_to(&ctx, config::BUILTIN_BROWSER_ADAPTER_ID).await;

        ctx.present_receiver_page().await;
        assert_eq!(
            opened(&launcher),
            vec!["http://192.168.0.101:38080/receiver".to_string()]
        );

        // 页面仍在轮询时不再重复打开。
        ctx.mark_receiver_active();
        ctx.present_receiver_page().await;
        assert_eq!(opened(&launcher).len(), 1);

        // 页面关闭后，下一次投屏重新打开。
        ctx.receiver_left();
        ctx.present_receiver_page().await;
        assert_eq!(opened(&launcher).len(), 2);
    }

    #[tokio::test]
    async fn an_internal_player_cast_never_opens_the_receiver_page() {
        let launcher = Arc::new(RecordingLauncher::default());
        let ctx = context(launcher.clone());
        ctx.runtime
            .registry()
            .set_plugins(vec![PluginPlayer {
                plugin_id: "dev.test".to_string(),
                player_id: "mpv".to_string(),
                name: "MPV".to_string(),
                transport: PlayerTransport::MpvIpc,
                executable: "mpv".to_string(),
                entry: None,
                args: Vec::new(),
                proxy: false,
                capabilities: crate::domain::default_capabilities(),
            }])
            .await;
        cast_to(&ctx, "plugin:dev.test:mpv").await;

        ctx.present_receiver_page().await;
        assert!(opened(&launcher).is_empty());
    }
}
