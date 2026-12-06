use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path as FsPath, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::Client;
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use tokio_util::io::ReaderStream;
use url::{Host, Url};

use crate::config;
use crate::infrastructure::net;

static LOCAL_HTTP_PORT: AtomicU16 = AtomicU16::new(0);

/// Limits for the media proxy's upstream client.
const CONNECT_TIMEOUT_SECS: u64 = 10;
const READ_TIMEOUT_SECS: u64 = 30;
const MAX_REDIRECTS: usize = 10;
/// CGNAT shared address space (RFC 6598), 100.64.0.0/10.
const CGNAT_BASE: [u8; 4] = [100, 64, 0, 0];
const CGNAT_PREFIX: u32 = 10;

/// Registers the app's own HTTP listener so the media proxy cannot fetch its
/// own endpoints (which would otherwise be a self-request loop or a way to
/// expose internal routes through the relay).
pub fn set_local_http_port(port: u16) {
    LOCAL_HTTP_PORT.store(port, Ordering::Relaxed);
}

/// 把会话里的 URI 换成浏览器可用的同源地址。
///
/// 本地文件（`file://` 或绝对路径）无法被 HTTP 页面加载；远端直链则可能
/// 被浏览器的跨域 / ORB 策略拦截。两者都改走本地转流端点，HLS 清单除外。
pub fn relay_uri(uri: &str) -> Option<String> {
    let uri = uri.trim();
    if uri.is_empty() {
        return None;
    }

    // 本地文件即使扩展名不受支持也转流，页面永远拿不到 file:// 地址。
    if is_local_source(uri) || is_relayable(uri) {
        Some(relay_url(uri))
    } else {
        Some(uri.to_string())
    }
}

/// 会话 URI 是否应由本地转流端点提供：本地文件，或远端 `http(s)` 直链。
///
/// HLS 清单除外 —— 清单里写的是分片地址，浏览器必须直接请求，转流只会
/// 把清单本身送出去而分片仍然指向原站。
///
/// 与 [`relay_uri`] 的唯一差别是本地 HLS 清单：页面侧仍然转流，播放器侧
/// （`relay.rs`）则放行原地址。
pub fn is_relayable(uri: &str) -> bool {
    let uri = uri.trim();
    !uri.is_empty() && !is_hls(uri) && (is_local_source(uri) || is_remote_http(uri))
}

/// 本地文件（`file://` 或绝对路径）。页面无法加载这类地址，必须转流。
fn is_local_source(uri: &str) -> bool {
    let uri = uri.trim();
    is_file_uri(uri) || local_path(uri).is_some()
}

/// 带版本号的转流地址；URI 变化时才换 URL，便于浏览器缓存。
fn relay_url(uri: &str) -> String {
    let mut hasher = DefaultHasher::new();
    uri.hash(&mut hasher);
    let mut url = String::from(config::RECEIVER_MEDIA_PATH);
    url.push_str(&format!("?v={:016x}", hasher.finish()));
    // 本地 HLS 清单必须转流给浏览器，但转流地址会丢掉 .m3u8 后缀；
    // 显式带上格式，让页面侧仍能选中 hls.js。
    if is_hls(uri) {
        url.push_str("&fmt=m3u8");
    }
    url
}

/// 当前会话可转流的本地文件路径。
pub fn local_media_path(uri: &str) -> Option<PathBuf> {
    local_path(uri).filter(|path| has_media_extension(path))
}

/// Whether the source is a direct remote file that can be relayed with Range.
pub fn is_remote_http(uri: &str) -> bool {
    let Ok(url) = Url::parse(uri.trim()) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some()
}

/// HLS manifests contain their own segment URLs, so the browser must fetch
/// them directly and the source has to allow CORS.
pub fn is_hls(uri: &str) -> bool {
    let uri = uri.trim();
    // 只看 URL 的 path 部分：查询串里出现 ".m3u8" 不代表这是 HLS 清单。
    let Ok(url) = Url::parse(uri) else {
        return false;
    };
    let path = url.path().to_ascii_lowercase();
    path.ends_with(".m3u8") || path.ends_with(".m3u")
}

fn local_path(uri: &str) -> Option<PathBuf> {
    let uri = uri.trim();
    if is_file_uri(uri) {
        Url::parse(uri).ok()?.to_file_path().ok()
    } else if FsPath::new(uri).is_absolute() {
        Some(PathBuf::from(uri))
    } else {
        None
    }
}

fn is_file_uri(uri: &str) -> bool {
    uri.get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("file:"))
}

fn has_media_extension(path: &FsPath) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            config::RECEIVER_MEDIA_EXTENSIONS
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(extension))
        })
}

#[derive(Debug)]
enum ByteRange {
    Full,
    Partial { start: u64, end: u64 },
}

#[derive(Debug)]
pub enum MediaServeError {
    NotFound,
    Forbidden,
    RangeNotSatisfiable(u64),
    Upstream(String),
}

impl IntoResponse for MediaServeError {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND.into_response(),
            Self::Forbidden => StatusCode::FORBIDDEN.into_response(),
            Self::RangeNotSatisfiable(length) => range_not_satisfiable(length),
            Self::Upstream(error) => {
                tracing::warn!("media relay failed: {error}");
                StatusCode::BAD_GATEWAY.into_response()
            }
        }
    }
}

/// Serves the current session source: local files from disk, remote direct
/// media through the app, and unsupported schemes as not found.
pub async fn serve_uri(uri: &str, range: Option<&str>) -> Result<Response, MediaServeError> {
    if let Some(path) = local_media_path(uri) {
        tracing::debug!("serving local media: {} (range={range:?})", path.display());
        return serve(&path, range).await;
    }
    if is_remote_http(uri) {
        tracing::debug!("proxying remote media: {uri} (range={range:?})");
        return serve_remote(uri, range).await;
    }
    Err(MediaServeError::NotFound)
}

/// 以流式响应提供本地媒体，支持 `Range`（视频拖动依赖它）。
pub async fn serve(path: &FsPath, range: Option<&str>) -> Result<Response, MediaServeError> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|_| MediaServeError::NotFound)?;
    let length = file
        .metadata()
        .await
        .map_err(|_| MediaServeError::NotFound)?
        .len();

    let range = match range {
        Some(value) => {
            parse_range(value, length).map_err(|()| MediaServeError::RangeNotSatisfiable(length))?
        }
        None => ByteRange::Full,
    };
    let (status, start, end) = match range {
        ByteRange::Full => (StatusCode::OK, 0, length.saturating_sub(1)),
        ByteRange::Partial { start, end } => (StatusCode::PARTIAL_CONTENT, start, end),
    };
    if start > 0 {
        file.seek(SeekFrom::Start(start))
            .await
            .map_err(|_| MediaServeError::NotFound)?;
    }

    let body_length = if length == 0 { 0 } else { end - start + 1 };
    let reader = file.take(body_length);
    let body = Body::from_stream(ReaderStream::with_capacity(
        reader,
        config::RECEIVER_STREAM_BUFFER_BYTES,
    ));

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type_for(path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_LENGTH, body_length.to_string());
    if matches!(range, ByteRange::Partial { .. }) {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{length}"),
        );
    }
    builder.body(body).map_err(|_| MediaServeError::NotFound)
}

/// Streams a remote single-file media source through the app, forwarding the
/// `Range` header so players can still seek.
pub async fn serve_remote(uri: &str, range: Option<&str>) -> Result<Response, MediaServeError> {
    let target = Url::parse(uri.trim()).map_err(|_| MediaServeError::Forbidden)?;
    validate_target(&target).map_err(|reason| {
        tracing::debug!("blocked media proxy target: {reason}");
        MediaServeError::Forbidden
    })?;

    let client = remote_client()
        .ok_or_else(|| MediaServeError::Upstream("media proxy client unavailable".to_string()))?;
    let mut request = client.get(target.as_str());
    if let Some(range) = range {
        request = request.header(header::RANGE, range);
    }

    let response = request
        .send()
        .await
        .map_err(|error| MediaServeError::Upstream(error.to_string()))?;
    let status = response.status();

    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        let mut builder = Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE);
        if let Some(value) = response.headers().get(header::CONTENT_RANGE) {
            builder = builder.header(header::CONTENT_RANGE, value);
        }
        return builder
            .body(Body::empty())
            .map_err(|error| MediaServeError::Upstream(error.to_string()));
    }
    if !status.is_success() {
        return Err(MediaServeError::Upstream(format!(
            "upstream returned {status}"
        )));
    }

    let upstream_headers = response.headers().clone();
    let body = Body::from_stream(response.bytes_stream());
    let mut builder = Response::builder()
        .status(status)
        .header(header::CACHE_CONTROL, "no-store");
    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
        header::CONTENT_ENCODING,
    ] {
        if let Some(value) = upstream_headers.get(&name) {
            builder = builder.header(name, value);
        }
    }
    builder
        .body(body)
        .map_err(|error| MediaServeError::Upstream(error.to_string()))
}

fn remote_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
                // A total request timeout would cut long media streams short;
                // bound each read instead so a stalled upstream cannot hang
                // the relay forever.
                .read_timeout(Duration::from_secs(READ_TIMEOUT_SECS))
                .dns_resolver(Arc::new(SafeDnsResolver))
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() >= MAX_REDIRECTS {
                        return attempt.error("too many redirects");
                    }
                    if validate_target(attempt.url()).is_err() {
                        return attempt.error("redirect target is not allowed");
                    }
                    attempt.follow()
                }))
                .user_agent(format!("{}/{}", config::APP_NAME, config::APP_VERSION))
                .build()
                .ok()
        })
        .as_ref()
}

/// Client for one-shot outbound requests (GENA NOTIFY). Shares the media
/// proxy's DNS guard so a callback host cannot resolve to a blocked address;
/// it has no redirects and a short connect timeout.
pub(crate) fn outbound_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
                .dns_resolver(Arc::new(SafeDnsResolver))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(format!("{}/{}", config::APP_NAME, config::APP_VERSION))
                .build()
                .ok()
        })
        .as_ref()
}

/// DNS resolver for the media proxy. It drops addresses that must never be
/// reached from a cast URI while still allowing ordinary LAN sources.
struct SafeDnsResolver;

impl Resolve for SafeDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let resolved = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { Box::new(error) })?;
            let addresses: Vec<SocketAddr> = resolved
                .filter(|address| !is_forbidden_ip(address.ip()))
                .collect();
            if addresses.is_empty() {
                return Err("target resolves only to blocked addresses".into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

pub(crate) fn validate_target(url: &Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("unsupported scheme {}", url.scheme()));
    }
    let Some(host) = url.host() else {
        return Err("missing host".to_string());
    };

    match &host {
        Host::Ipv4(ip) => validate_ip(IpAddr::V4(*ip))?,
        Host::Ipv6(ip) => validate_ip(IpAddr::V6(*ip))?,
        Host::Domain(domain) if domain.eq_ignore_ascii_case("localhost") => {
            return Err("localhost is not allowed".to_string());
        }
        Host::Domain(_) => {}
    }

    if host_is_local(&host)
        && url
            .port_or_known_default()
            .is_some_and(|port| port == LOCAL_HTTP_PORT.load(Ordering::Relaxed))
    {
        return Err("the app's own HTTP endpoint is not allowed".to_string());
    }

    // These two paths recurse into the session source. Reject them even when a
    // hostname resolves to a local address, which would otherwise bypass the
    // literal-host check above.
    let path = url.path();
    if path == config::RECEIVER_MEDIA_PATH
        || path == config::PLAYER_STREAM_PATH
        || path.starts_with(&format!("{}/", config::PLAYER_STREAM_PATH))
    {
        return Err("the app's relay endpoints are not allowed".to_string());
    }
    Ok(())
}

fn validate_ip(ip: IpAddr) -> Result<(), String> {
    if is_forbidden_ip(ip) {
        Err(format!("address {ip} is not allowed"))
    } else {
        Ok(())
    }
}

pub(crate) fn is_forbidden_ip(ip: IpAddr) -> bool {
    let ip = match ip {
        IpAddr::V6(ip) => ip
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(ip)),
        ip => ip,
    };
    match ip {
        IpAddr::V4(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_broadcast()
                || ip.is_link_local()
                || in_ipv4_range(ip, CGNAT_BASE, CGNAT_PREFIX)
                || ip.octets()[0] >= 240
                || ip.octets()[0] == 0
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unicast_link_local()
        }
    }
}

fn in_ipv4_range(ip: Ipv4Addr, base: [u8; 4], prefix: u32) -> bool {
    let mask = u32::MAX << (32 - prefix);
    (u32::from(ip) & mask) == (u32::from(Ipv4Addr::from(base)) & mask)
}

fn host_is_local(host: &Host<&str>) -> bool {
    match host {
        Host::Ipv4(ip) => *ip == Ipv4Addr::LOCALHOST || net::local_ipv4s().contains(ip),
        Host::Ipv6(ip) => ip.is_loopback() || ip.is_unspecified(),
        Host::Domain(_) => false,
    }
}

/// 416 响应体里必须带上完整长度。
pub fn range_not_satisfiable(length: u64) -> Response {
    (
        StatusCode::RANGE_NOT_SATISFIABLE,
        [(header::CONTENT_RANGE, format!("bytes */{length}"))],
    )
        .into_response()
}

fn parse_range(value: &str, length: u64) -> Result<ByteRange, ()> {
    let spec = value
        .strip_prefix("bytes=")
        .ok_or(())?
        .split(',')
        .next()
        .unwrap_or_default()
        .trim();
    let (start_raw, end_raw) = spec.split_once('-').ok_or(())?;
    if length == 0 {
        return Err(());
    }

    let (start, end) = if start_raw.is_empty() {
        let suffix: u64 = end_raw.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        (length.saturating_sub(suffix), length - 1)
    } else {
        let start: u64 = start_raw.parse().map_err(|_| ())?;
        if start >= length {
            return Err(());
        }
        let end = if end_raw.is_empty() {
            length - 1
        } else {
            let end: u64 = end_raw.parse().map_err(|_| ())?;
            if end < start {
                return Err(());
            }
            end.min(length - 1)
        };
        (start, end)
    };

    Ok(ByteRange::Partial { start, end })
}

/// 扩展名 → MIME。浏览器据此决定是否交给 `<video>`。
fn content_type_for(path: &FsPath) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mpg" | "mpeg" => "video/mpeg",
        "ts" | "m2ts" => "video/mp2t",
        "flv" => "video/x-flv",
        "wmv" => "video/x-ms-wmv",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn relays_local_and_direct_remote_media() {
        // 本地绝对路径 → 转流地址。
        let relayed = relay_uri("C:\\Media\\demo.mp4").unwrap();
        assert!(
            relayed.starts_with(config::RECEIVER_MEDIA_PATH),
            "{relayed}"
        );
        assert!(relayed.contains("?v="), "{relayed}");

        // file:// 同样转流，页面永远拿不到 file 方案。
        let file_uri = relay_uri("file:///C:/Media/demo.mp4").unwrap();
        assert!(
            file_uri.starts_with(config::RECEIVER_MEDIA_PATH),
            "{file_uri}"
        );

        // 远端直链 → 同源转流，避开跨域 / ORB。
        let remote = relay_uri("https://example.com/a.mp4").unwrap();
        assert!(remote.starts_with(config::RECEIVER_MEDIA_PATH), "{remote}");
        assert!(remote.contains("?v="), "{remote}");

        // HLS 清单保留原地址：分片仍由浏览器直接请求。
        assert_eq!(
            relay_uri("https://example.com/live.m3u8?token=1").unwrap(),
            "https://example.com/live.m3u8?token=1"
        );
        assert_eq!(
            relay_uri("HTTPS://EXAMPLE.COM/LIVE.M3U8?TOKEN=1").unwrap(),
            "HTTPS://EXAMPLE.COM/LIVE.M3U8?TOKEN=1"
        );

        // 空串无意义。
        assert_eq!(relay_uri("  "), None);
    }

    #[test]
    fn local_media_path_requires_media_extension() {
        let media = std::env::temp_dir().join("lumacast-test.mp4");
        assert_eq!(
            local_media_path(&media.to_string_lossy()),
            Some(media.clone())
        );

        assert!(local_media_path("C:\\Media\\notes.txt").is_none());
        assert!(local_media_path("relative/demo.mp4").is_none());
    }

    #[test]
    fn content_type_follows_extension() {
        assert_eq!(content_type_for(Path::new("a.mp4")), "video/mp4");
        assert_eq!(content_type_for(Path::new("a.mkv")), "video/x-matroska");
        assert_eq!(
            content_type_for(Path::new("a.m3u8")),
            "application/octet-stream"
        );
    }

    #[tokio::test]
    async fn relays_remote_media_and_forwards_range() {
        use axum::http::HeaderMap;
        use axum::routing::get;
        use axum::Router;

        // Loopback is intentionally rejected by the proxy, so the fixture
        // listens on a LAN address. Skip on hosts without one.
        let Some(interface) = net::lan_interfaces().into_iter().next() else {
            return;
        };
        let listener = tokio::net::TcpListener::bind((interface.ip, 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = Router::new().route(
            "/media",
            get(|headers: HeaderMap| async move {
                assert_eq!(
                    headers
                        .get(header::RANGE)
                        .and_then(|value| value.to_str().ok()),
                    Some("bytes=2-4")
                );
                (
                    StatusCode::PARTIAL_CONTENT,
                    [
                        (header::CONTENT_TYPE, "video/mp4"),
                        (header::CONTENT_RANGE, "bytes 2-4/10"),
                        (header::ACCEPT_RANGES, "bytes"),
                    ],
                    vec![3u8, 4u8, 5u8],
                )
            }),
        );
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let response = serve_remote(
            &format!("http://{}:{port}/media", interface.ip),
            Some("bytes=2-4"),
        )
        .await
        .unwrap();

        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 2-4/10")
        );
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(&body[..], &[3, 4, 5]);
    }

    #[test]
    fn rejects_loopback_link_local_and_non_http_targets() {
        for uri in [
            "http://127.0.0.1/a.mp4",
            "http://localhost/a.mp4",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/a.mp4",
            "file:///C:/Media/demo.mp4",
            "ftp://example.com/a.mp4",
        ] {
            let url = Url::parse(uri).unwrap();
            assert!(validate_target(&url).is_err(), "{uri} should be blocked");
        }
    }

    #[test]
    fn allows_ordinary_public_and_private_lan_targets() {
        for uri in [
            "https://example.com/a.mp4",
            "http://192.168.1.20:8080/a.mp4",
            "http://10.0.0.8/a.mp4",
            "http://172.16.1.5/a.mp4",
        ] {
            let url = Url::parse(uri).unwrap();
            assert!(validate_target(&url).is_ok(), "{uri} should be allowed");
        }
    }

    #[test]
    fn rejects_its_own_http_endpoint() {
        let url = Url::parse(&format!(
            "http://127.0.0.1:{}/receiver/media",
            config::DEFAULT_HTTP_PORT
        ))
        .unwrap();
        let result = validate_target(&url);
        assert!(result.is_err(), "loopback is blocked regardless of port");
    }

    #[test]
    fn rejects_relay_paths_even_on_external_hosts() {
        for uri in [
            "https://example.com/receiver/media",
            "https://example.com/player/stream/token",
        ] {
            let url = Url::parse(uri).unwrap();
            assert!(validate_target(&url).is_err(), "{uri} should be blocked");
        }
    }

    #[test]
    fn parses_byte_ranges() {
        assert!(matches!(
            parse_range("bytes=0-9", 100),
            Ok(ByteRange::Partial { start: 0, end: 9 })
        ));
        // 后缀形式：最后 10 字节。
        assert!(matches!(
            parse_range("bytes=-10", 100),
            Ok(ByteRange::Partial { start: 90, end: 99 })
        ));
        // 开区间到结尾。
        assert!(matches!(
            parse_range("bytes=95-", 100),
            Ok(ByteRange::Partial { start: 95, end: 99 })
        ));
        // 非法输入。
        assert!(parse_range("bytes=200-", 100).is_err());
        assert!(parse_range("bytes=5-2", 100).is_err());
        assert!(parse_range("nope", 100).is_err());
    }
}
