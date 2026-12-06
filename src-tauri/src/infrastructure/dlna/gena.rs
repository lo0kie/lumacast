use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;
use uuid::Uuid;

use crate::application::Runtime;
use crate::config;
use crate::domain::MediaSession;

use super::util::{format_dlna_time, xml_escape};

/// UPnP XML namespaces emitted in GENA notifications.
const NS_AVT: &str = "urn:schemas-upnp-org:metadata-1-0/AVT/";
const NS_RCS: &str = "urn:schemas-upnp-org:metadata-1-0/RCS/";
const NS_EVENT: &str = "urn:schemas-upnp-org:event-1-0";
const NS_CM: &str = "urn:schemas-upnp-org:metadata-1-0/CM/";

struct Subscriber {
    service: String,
    callback: Url,
    expires_at: Instant,
    subscribed_at: Instant,
    seq: u32,
}

pub struct GenaHub {
    subscribers: RwLock<HashMap<String, Subscriber>>,
    /// Bounds detached SUBSCRIBE-triggered notifications so a flood of
    /// subscriptions cannot create unbounded tasks waiting on a slow peer.
    /// A busy hub drops the current round instead of queueing it.
    notify_permits: Semaphore,
}

impl Default for GenaHub {
    fn default() -> Self {
        Self::new()
    }
}

/// SUBSCRIBE / RENEW 送来的超时统一收敛到允许区间。
fn clamp_timeout(timeout_secs: u64) -> u64 {
    timeout_secs.clamp(config::GENA_MIN_TIMEOUT_SECS, config::GENA_MAX_TIMEOUT_SECS)
}

impl GenaHub {
    pub fn new() -> Self {
        Self {
            subscribers: RwLock::new(HashMap::new()),
            notify_permits: Semaphore::new(1),
        }
    }

    pub async fn subscribe(&self, service: String, callback: Url, timeout_secs: u64) -> String {
        let sid = format!("uuid:{}", Uuid::new_v4());
        let timeout = clamp_timeout(timeout_secs);
        let mut subscribers = self.subscribers.write().await;
        // The map is keyed by random SIDs, so a peer cannot renew its way out
        // of the cap. Once full, drop the earliest-expiring subscription.
        if subscribers.len() >= config::GENA_MAX_SUBSCRIBERS {
            if let Some(oldest) = subscribers
                .iter()
                .min_by_key(|(_, subscriber)| subscriber.expires_at)
                .map(|(sid, _)| sid.clone())
            {
                subscribers.remove(&oldest);
            }
        }
        subscribers.insert(
            sid.clone(),
            Subscriber {
                service,
                callback,
                expires_at: Instant::now() + Duration::from_secs(timeout),
                subscribed_at: Instant::now(),
                seq: 0,
            },
        );
        sid
    }

    pub async fn renew(&self, sid: &str, timeout_secs: u64) -> Option<u64> {
        let timeout = clamp_timeout(timeout_secs);
        let mut subscribers = self.subscribers.write().await;
        let subscriber = subscribers.get_mut(sid)?;
        subscriber.expires_at = Instant::now() + Duration::from_secs(timeout);
        subscriber.subscribed_at = Instant::now();
        Some(timeout)
    }

    pub async fn unsubscribe(&self, sid: &str) {
        self.subscribers.write().await.remove(sid);
    }

    /// 返回 SUBSCRIBE 响应应宣告的有效期。续订返回完整钳制时长；首次订阅
    /// 尚未经过时间衰减，也返回同一个值，避免响应比实际存储寿命短。
    pub async fn timeout_for(&self, sid: &str) -> Option<u64> {
        let subscribers = self.subscribers.read().await;
        let subscriber = subscribers.get(sid)?;
        let remaining = subscriber
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs();
        let granted = clamp_timeout(
            subscriber
                .expires_at
                .checked_duration_since(subscriber.subscribed_at)
                .map(|lifetime| lifetime.as_secs())
                .unwrap_or(config::GENA_DEFAULT_TIMEOUT_SECS),
        );
        // 只在剩余时间明显少于授权时长时报告剩余值，用于续订周期已过大半
        // 的场景；刚订阅时不能因为取整把 TIMEOUT 报成低于 MIN。
        Some(if remaining + 1 < granted {
            remaining
        } else {
            granted
        })
    }

    pub async fn notify(&self, runtime: &Arc<Runtime>) {
        let Ok(_permit) = self.notify_permits.try_acquire() else {
            return;
        };
        if self.subscribers.read().await.is_empty() {
            return;
        }
        let (session, volume, muted) = (runtime.session().await, runtime.volume(), runtime.muted());

        let subscribers: Vec<(String, String, Url, u32)> = {
            let mut subscribers = self.subscribers.write().await;
            let now = Instant::now();
            subscribers.retain(|_, subscriber| subscriber.expires_at > now);
            subscribers
                .iter()
                .map(|(sid, subscriber)| {
                    (
                        sid.clone(),
                        subscriber.service.clone(),
                        subscriber.callback.clone(),
                        subscriber.seq,
                    )
                })
                .collect()
        };

        let av_transport = last_change_av_transport(&session);
        let rendering_control = last_change_rendering_control(volume, muted);
        let connection_manager = last_change_connection_manager();
        let mut tasks = JoinSet::new();

        for (sid, service, callback, seq) in subscribers {
            let body = match service.as_str() {
                config::SERVICE_AV_TRANSPORT => av_transport.clone(),
                config::SERVICE_RENDERING_CONTROL => rendering_control.clone(),
                config::SERVICE_CONNECTION_MANAGER => connection_manager.clone(),
                _ => continue,
            };
            tasks.spawn(async move {
                let result = send_notify(&callback, &sid, seq, &body).await;
                (sid, result)
            });
        }

        let mut delivered = Vec::new();
        let mut expired = Vec::new();
        while let Some(result) = tasks.join_next().await {
            let Ok((sid, result)) = result else {
                continue;
            };
            match result {
                Ok(()) => delivered.push(sid),
                Err(_) => expired.push(sid),
            }
        }

        let mut subscribers = self.subscribers.write().await;
        for sid in delivered {
            if let Some(subscriber) = subscribers.get_mut(&sid) {
                subscriber.seq = subscriber.seq.wrapping_add(1);
            }
        }
        for sid in expired {
            subscribers.remove(&sid);
        }
    }
}

async fn send_notify(
    callback: &Url,
    sid: &str,
    seq: u32,
    body: &str,
) -> Result<(), std::io::Error> {
    send_notify_with_timeout(
        callback,
        sid,
        seq,
        body,
        Duration::from_secs(config::GENA_NOTIFY_TIMEOUT_SECS),
    )
    .await
}

async fn send_notify_with_timeout(
    callback: &Url,
    sid: &str,
    seq: u32,
    body: &str,
    timeout: Duration,
) -> Result<(), std::io::Error> {
    super::media::validate_target(callback).map_err(|reason| {
        std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("callback target is not allowed: {reason}"),
        )
    })?;
    if callback.host_str().is_none() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "callback has no host",
        ));
    }
    let client = super::media::outbound_client()
        .ok_or_else(|| std::io::Error::other("unable to build the GENA notify client"))?;
    let request = client
        .request(
            reqwest::Method::from_bytes(b"NOTIFY")
                .map_err(|error| std::io::Error::other(error.to_string()))?,
            callback.as_str(),
        )
        .header("CONTENT-TYPE", "text/xml; charset=\"utf-8\"")
        .header("NT", "upnp:event")
        .header("NTS", "upnp:propchange")
        .header("SID", sid)
        .header("SEQ", seq.to_string())
        .body(body.to_string());

    let response = tokio::time::timeout(timeout, request.send())
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "GENA notify timed out"))?
        .map_err(std::io::Error::other)?;
    if !response.status().is_success() {
        return Err(std::io::Error::other(format!(
            "GENA notify returned HTTP {}",
            response.status().as_u16()
        )));
    }
    Ok(())
}

fn last_change_av_transport(session: &MediaSession) -> String {
    let inner = format!(
        r#"<Event xmlns="{ns}"><InstanceID val="0"><TransportState val="{state}"/><CurrentTrackURI val="{uri}"/><CurrentTrackMetaData val="{metadata}"/><CurrentTrackDuration val="{duration}"/><RelativeTimePosition val="{position}"/></InstanceID></Event>"#,
        ns = NS_AVT,
        state = session.state.dlna_name(),
        uri = xml_escape(session.uri.as_deref().unwrap_or("")),
        metadata = xml_escape(session.metadata.as_deref().unwrap_or("")),
        duration = format_dlna_time(session.duration_secs.unwrap_or(0.0)),
        position = format_dlna_time(session.position_secs)
    );
    propertyset(&inner)
}

fn last_change_rendering_control(volume: u8, muted: bool) -> String {
    let inner = format!(
        r#"<Event xmlns="{ns}"><InstanceID val="0"><Volume channel="Master" val="{volume}"/><Mute channel="Master" val="{mute}"/></InstanceID></Event>"#,
        ns = NS_RCS,
        mute = u8::from(muted)
    );
    propertyset(&inner)
}

fn last_change_connection_manager() -> String {
    let inner = format!(
        r#"<Event xmlns="{ns}"><InstanceID val="0"><SourceProtocolInfo val="{protocols}"/><SinkProtocolInfo val="{protocols}"/><CurrentConnectionIDs val="0"/></InstanceID></Event>"#,
        ns = NS_CM,
        protocols = xml_escape(config::SINK_PROTOCOL_INFO),
    );
    propertyset(&inner)
}

fn propertyset(inner: &str) -> String {
    format!(
        r#"<e:propertyset xmlns:e="{ns}"><e:property><LastChange>{}</LastChange></e:property></e:propertyset>"#,
        xml_escape(inner),
        ns = NS_EVENT
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::dto::AppStatus;
    use crate::application::ports::{EventSink, MediaPlayer, MediaPlayerFactory};
    use crate::domain::{DomainEvent, PlayerAdapter, Settings};
    use crate::infrastructure::player::MockPlayer;
    use async_trait::async_trait;

    struct NoopSink;

    impl EventSink for NoopSink {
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

    fn runtime() -> Arc<Runtime> {
        Arc::new(Runtime::new(
            Settings::default(),
            Arc::new(MockFactory),
            Arc::new(NoopSink),
            "uuid:test".to_string(),
        ))
    }

    #[tokio::test]
    async fn renews_known_subscription_and_rejects_unknown() {
        let hub = GenaHub::new();
        let callback = Url::parse("http://192.168.0.9:9000/event").unwrap();
        let sid = hub.subscribe("AVTransport".to_string(), callback, 60).await;

        assert_eq!(hub.renew(&sid, 120).await, Some(120));
        assert_eq!(hub.renew("uuid:missing", 120).await, None);

        hub.unsubscribe(&sid).await;
        assert_eq!(hub.renew(&sid, 120).await, None);
    }

    #[test]
    fn last_change_escapes_metadata_twice_for_embedding() {
        let session = MediaSession {
            state: crate::domain::TransportState::Playing,
            uri: Some("http://example.com/a&b.mp4".to_string()),
            metadata: Some("<DIDL-Lite><title>A & B</title></DIDL-Lite>".to_string()),
            ..MediaSession::default()
        };

        // The inner Event document is escaped once, then embedded as text inside
        // the event property, which escapes it a second time.
        let xml = last_change_av_transport(&session);
        assert!(xml.contains("a&amp;amp;b.mp4"));
        assert!(xml.contains("&amp;lt;DIDL-Lite&amp;gt;"));
        assert!(xml.contains("PLAYING"));
    }

    #[tokio::test]
    async fn loopback_callback_is_rejected() {
        let callback = Url::parse("http://127.0.0.1:9000/event").unwrap();
        let result = send_notify_with_timeout(
            &callback,
            "uuid:test",
            0,
            "<Event/>",
            Duration::from_millis(100),
        )
        .await;

        assert!(matches!(
            result,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied
        ));
    }

    #[tokio::test]
    async fn busy_hub_skips_the_round_instead_of_queueing() {
        let hub = GenaHub::new();
        let permit = hub.notify_permits.try_acquire().expect("hub starts idle");
        let runtime = runtime();

        tokio::time::timeout(Duration::from_millis(50), hub.notify(&runtime))
            .await
            .expect("a busy hub must not wait for the current round");

        assert!(hub.notify_permits.try_acquire().is_err());
        drop(permit);
        assert!(hub.notify_permits.try_acquire().is_ok());
    }
}
