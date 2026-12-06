use std::sync::atomic::{AtomicU16, Ordering};

use url::Url;
use uuid::Uuid;

use crate::application::ports::MediaRelay;
use crate::config;

use super::media::is_relayable;

/// Local, tokenized media relay for players that should not fetch the source
/// URI directly.
///
/// The endpoint only ever serves the current session, and the token is
/// regenerated on every process start. HLS is intentionally excluded: a
/// manifest served through the relay would still point at the original
/// segment URLs, so players should receive the manifest itself.
pub struct StreamRelay {
    token: String,
    port: AtomicU16,
}

impl StreamRelay {
    pub fn new() -> Self {
        Self {
            token: Uuid::new_v4().simple().to_string(),
            port: AtomicU16::new(0),
        }
    }

    /// Called by the DLNA service when the HTTP listener starts or stops.
    pub fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::Relaxed);
    }

    pub fn is_authorized(&self, token: &str) -> bool {
        !token.is_empty() && token == self.token
    }
}

impl Default for StreamRelay {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaRelay for StreamRelay {
    fn url_for(&self, uri: &str) -> Option<String> {
        if !is_proxyable(uri) {
            return None;
        }
        let port = self.port.load(Ordering::Relaxed);
        if port == 0 {
            return None;
        }
        let mut url = Url::parse(&format!("http://{}:{port}", config::LOOPBACK_HOST)).ok()?;
        url.set_path(&self.stream_path());
        Some(url.to_string())
    }

    fn is_relay_url(&self, uri: &str) -> bool {
        let Ok(url) = Url::parse(uri.trim()) else {
            return false;
        };
        let port = self.port.load(Ordering::Relaxed);
        port != 0
            && url.scheme() == "http"
            && url.host_str() == Some(config::LOOPBACK_HOST)
            && url.port() == Some(port)
            && url.path() == self.stream_path()
    }
}

impl StreamRelay {
    /// `/player/stream/<token>`；`Url::set_path` 会按需转义 token。
    fn stream_path(&self) -> String {
        format!("{}/{}", config::PLAYER_STREAM_PATH, self.token)
    }
}

/// 播放器侧只转流直链媒体：本地文件、远端 `http(s)`，HLS 清单放行。
fn is_proxyable(uri: &str) -> bool {
    is_relayable(uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_relays_direct_media_sources() {
        let relay = StreamRelay::new();
        relay.set_port(config::DEFAULT_HTTP_PORT);

        assert!(relay.url_for("C:\\Media\\demo.mp4").is_some());
        assert!(relay
            .url_for("https://example.com/demo.mp4")
            .unwrap()
            .starts_with(&format!(
                "http://127.0.0.1:{}/player/stream/",
                config::DEFAULT_HTTP_PORT
            )));
        assert!(relay
            .url_for("https://example.com/live.m3u8?token=1")
            .is_none());
        assert!(relay.url_for("rtsp://example.com/live").is_none());
    }

    #[test]
    fn no_url_before_the_http_server_starts() {
        let relay = StreamRelay::new();
        assert!(relay.url_for("C:\\Media\\demo.mp4").is_none());
    }

    #[test]
    fn rejects_wrong_tokens() {
        let relay = StreamRelay::new();
        assert!(!relay.is_authorized(""));
        assert!(!relay.is_authorized("nope"));
    }

    #[test]
    fn recognizes_its_own_relay_urls_only() {
        let relay = StreamRelay::new();
        relay.set_port(config::DEFAULT_HTTP_PORT);
        let url = relay.url_for("https://example.com/demo.mp4").unwrap();

        assert!(relay.is_relay_url(&url));
        assert!(!relay.is_relay_url("https://example.com/demo.mp4"));
        assert!(!relay.is_relay_url(&format!(
            "http://127.0.0.1:{}/player/stream/other",
            config::DEFAULT_HTTP_PORT
        )));
    }
}
