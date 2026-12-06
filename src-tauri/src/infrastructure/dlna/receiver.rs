use std::sync::Arc;

use axum::extract::{Extension, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::application::assets::ReceiverAssets;
use crate::application::{AppStatus, ProgressReport, ReceiverStatus, TransportCommand};
use crate::config;

use super::media;
use super::DlnaContext;

/// 浏览器接收页资产、它的 JSON API，以及本地媒体转流。
///
/// 与 DLNA 协议（description / SCPD / SOAP / GENA）是两件事，因此单独成模块。
/// 返回与上层同一状态类型的 router，由调用方统一 `.with_state`；
/// 资产通过 `Extension` 注入，避免把状态类型再分化出一套。
pub fn router(assets: Arc<dyn ReceiverAssets>) -> Router<Arc<DlnaContext>> {
    Router::new()
        .route("/", get(root))
        .route(config::RECEIVER_PAGE_PATH, get(page))
        .route(config::RECEIVER_HTML_PATH, get(page))
        .route(config::RECEIVER_JS_PATH, get(script))
        .route(config::RECEIVER_HLS_JS_PATH, get(hls))
        .route(config::RECEIVER_MEDIA_PATH, get(stream))
        .route(config::API_STATUS_PATH, get(status))
        .route(config::API_TRANSPORT_PATH, post(transport))
        .route(config::API_PROGRESS_PATH, post(progress))
        .route(config::API_RECEIVER_LEAVE_PATH, post(leave))
        .layer(Extension(assets))
}

/// 只保留接收页需要的字段，设置与播放器路径不外泄。
fn view(status: &AppStatus) -> ReceiverStatus {
    let mut session = status.device.session.clone();
    // 浏览器无法从 HTTP 页面加载 file://，改由本地端点转流。
    session.uri = session.uri.as_deref().and_then(media::relay_uri);
    let browser = status.device.session.target.as_deref().is_some_and(|id| {
        status.players.iter().any(|adapter| {
            adapter.id == id && adapter.transport == crate::domain::PlayerTransport::Browser
        })
    });
    ReceiverStatus {
        name: status.settings.friendly_name.clone(),
        running: status.device.running,
        session,
        browser,
        volume: status.device.volume,
        muted: status.device.muted,
    }
}

async fn root() -> &'static str {
    "LumaCast DLNA renderer"
}

/// 资产文件名固定且随二进制发布，可以长期缓存；HTML 必须每次校验。
const LONG_CACHE: &str = "public, max-age=31536000, immutable";

fn static_asset(body: &'static [u8], content_type: &'static str, cache: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache),
        ],
        body,
    )
        .into_response()
}

async fn page(
    State(ctx): State<Arc<DlnaContext>>,
    Extension(assets): Extension<Arc<dyn ReceiverAssets>>,
) -> Response {
    // 页面刚打开，即使第一次轮询还没到也算接收页在位。
    ctx.mark_receiver_active();
    static_asset(assets.html(), "text/html; charset=utf-8", "no-store")
}

async fn script(Extension(assets): Extension<Arc<dyn ReceiverAssets>>) -> Response {
    static_asset(
        assets.script(),
        "text/javascript; charset=utf-8",
        LONG_CACHE,
    )
}

async fn hls(Extension(assets): Extension<Arc<dyn ReceiverAssets>>) -> Response {
    static_asset(assets.hls(), "text/javascript; charset=utf-8", LONG_CACHE)
}

async fn status(State(ctx): State<Arc<DlnaContext>>) -> Json<ReceiverStatus> {
    // 每秒一次的状态轮询就是接收页的心跳。
    ctx.mark_receiver_active();
    Json(view(&ctx.runtime.status().await))
}

async fn transport(
    State(ctx): State<Arc<DlnaContext>>,
    Json(command): Json<TransportCommand>,
) -> Response {
    tracing::debug!("receiver transport: {command:?}");
    ctx.mark_receiver_active();
    match ctx.runtime.transport(command).await {
        Ok(status) => Json(view(&status)).into_response(),
        Err(error) => {
            tracing::warn!("receiver transport failed: {error}");
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response()
        }
    }
}

async fn progress(
    State(ctx): State<Arc<DlnaContext>>,
    Json(progress): Json<ProgressReport>,
) -> StatusCode {
    tracing::debug!(
        "receiver progress: position={:.1}, duration={:?}",
        progress.position_secs,
        progress.duration_secs
    );
    ctx.mark_receiver_active();
    ctx.runtime
        .report_browser_progress(progress.position_secs, progress.duration_secs)
        .await;
    StatusCode::NO_CONTENT
}

/// 接收页关闭时的信标。页面关掉后没有轮询，必须立即让“页面在位”失效，
/// 否则下一次投屏会误以为页面还在，屏幕上不会有任何反应。
async fn leave(State(ctx): State<Arc<DlnaContext>>) -> StatusCode {
    tracing::debug!("receiver page left");
    ctx.receiver_left();
    StatusCode::NO_CONTENT
}

/// 把当前会话媒体转流给浏览器，支持 Range。
async fn stream(State(ctx): State<Arc<DlnaContext>>, headers: HeaderMap) -> Response {
    let Some(uri) = ctx.runtime.session_uri().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let uri = uri.as_str();
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    tracing::debug!("receiver media request: range={range:?}");

    match media::serve_uri(uri, range).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use crate::application::assets::ReceiverAssets;
    use crate::application::AppStatus;
    use crate::domain::{DeviceStatus, MediaSession, Settings};
    use crate::infrastructure::assets::EmbeddedReceiverAssets;

    use super::*;

    fn status_with_uri(uri: Option<&str>) -> AppStatus {
        AppStatus {
            device: DeviceStatus {
                running: true,
                friendly_name: "客厅".to_string(),
                udn: "uuid:test".to_string(),
                address: Some("192.168.0.101:38080".to_string()),
                port: 38080,
                interfaces: vec!["WLAN".to_string()],
                session: MediaSession {
                    uri: uri.map(ToString::to_string),
                    ..MediaSession::default()
                },
                volume: 55,
                muted: false,
            },
            settings: Settings {
                friendly_name: "客厅".to_string(),
                ..Settings::default()
            },
            players: Vec::new(),
            player_available: true,
            player_error: None,
        }
    }

    #[test]
    fn embedded_assets_are_present() {
        let assets = EmbeddedReceiverAssets;
        let html = std::str::from_utf8(assets.html()).unwrap();
        // 标题带 data-i18n 属性，所以只断言开标签而不是完整的 `<title>`。
        assert!(html.contains("<title"), "html 应包含标题");
        assert!(html.contains("receiver.js"));
        assert!(!assets.script().is_empty());
        assert!(!assets.hls().is_empty());
    }

    #[test]
    fn view_exposes_only_receiver_fields() {
        let value = serde_json::to_value(view(&status_with_uri(None))).unwrap();
        assert_eq!(value["name"], "客厅");
        assert_eq!(value["volume"], 55);
        assert_eq!(value["session"]["positionSecs"], 0.0);
        // 设置与播放器信息不外泄。
        assert!(value.get("settings").is_none());
        assert!(value.get("playerAvailable").is_none());
    }

    #[test]
    fn view_relays_media_through_http() {
        let value = serde_json::to_value(view(&status_with_uri(Some("file:///C:/Media/demo.mp4"))))
            .unwrap();
        let uri = value["session"]["uri"].as_str().unwrap();
        assert!(uri.starts_with(crate::config::RECEIVER_MEDIA_PATH), "{uri}");

        // 远端直链同样转流，避开跨域 / ORB。
        let remote = view(&status_with_uri(Some("https://example.com/demo.mp4")));
        let value = serde_json::to_value(remote).unwrap();
        let uri = value["session"]["uri"].as_str().unwrap();
        assert!(uri.starts_with(crate::config::RECEIVER_MEDIA_PATH), "{uri}");

        // HLS 清单保留原地址。
        let hls = view(&status_with_uri(Some(
            "https://example.com/live.m3u8?token=1",
        )));
        let value = serde_json::to_value(hls).unwrap();
        assert_eq!(
            value["session"]["uri"],
            "https://example.com/live.m3u8?token=1"
        );
    }

    #[test]
    fn view_never_exposes_file_scheme() {
        for uri in [
            "file:///C:/Media/demo.mp4",
            "file://server/share/demo.mp4",
            "file:C:/Media/demo.mp4",
        ] {
            let value = serde_json::to_value(view(&status_with_uri(Some(uri)))).unwrap();
            let returned = value["session"]["uri"].as_str().unwrap();
            assert!(
                returned.starts_with(crate::config::RECEIVER_MEDIA_PATH),
                "{uri} -> {returned}"
            );
        }
    }
}
