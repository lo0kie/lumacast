use std::sync::{Arc, OnceLock};

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post, MethodRouter};
use axum::Router;
use url::Url;

use crate::application::assets::ReceiverAssets;
use crate::config;

use super::media;
use super::{description, receiver, scpd, soap, DlnaContext};

/// DLNA 协议端点 + 浏览器接收页。
///
/// 协议部分（description / SCPD / SOAP / GENA）与页面部分各自成模块，
/// 这里只做挂载，避免协议层继续膨胀。
pub fn router(ctx: Arc<DlnaContext>, assets: Arc<dyn ReceiverAssets>) -> Router {
    Router::new()
        .route(config::DESCRIPTION_PATH, get(description_handler))
        .route(
            config::AV_TRANSPORT_SCPD_PATH,
            scpd_route(scpd::av_transport),
        )
        .route(
            config::RENDERING_CONTROL_SCPD_PATH,
            scpd_route(scpd::rendering_control),
        )
        .route(
            config::CONNECTION_MANAGER_SCPD_PATH,
            scpd_route(scpd::connection_manager),
        )
        .route(config::CONTROL_PATH, post(control_handler))
        .route(config::EVENT_PATH, any(event_handler))
        .route(
            &format!("{}/{{token}}", config::PLAYER_STREAM_PATH),
            get(player_stream_handler),
        )
        .merge(receiver::router(assets))
        .with_state(ctx)
}

/// Tokenized relay for internal players that opt into app-side forwarding.
/// Only the current session is exposed, never arbitrary URLs.
async fn player_stream_handler(
    State(ctx): State<Arc<DlnaContext>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !ctx.relay.is_authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let Some(uri) = ctx.runtime.session_uri().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let uri = uri.as_str();
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    tracing::debug!("player relay request: range={range:?}");

    match media::serve_uri(uri, range).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

async fn description_handler(State(ctx): State<Arc<DlnaContext>>) -> Response {
    let settings = ctx.runtime.settings().await;
    xml_response(description::build(&settings, &ctx.udn))
}

/// 三个 SCPD 端点的行为完全一致，只差生成哪份 XML，因此共用一个工厂。
fn scpd_route(build: fn() -> String) -> MethodRouter<Arc<DlnaContext>> {
    let cache = Arc::new(OnceLock::<String>::new());
    get(move || {
        let cache = cache.clone();
        async move {
            let xml = cache.get_or_init(build);
            xml_response(xml.clone())
        }
    })
}

async fn control_handler(
    State(ctx): State<Arc<DlnaContext>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    body: String,
) -> Response {
    // DLNA control points never send browser origins. Reject cross-site
    // requests so a malicious page cannot drive playback with a simple
    // `text/plain` POST (which bypasses CORS preflight).
    if headers.contains_key(header::ORIGIN) || headers.contains_key("sec-fetch-site") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let service = normalize_service(&service);
    let action = headers
        .get("SOAPACTION")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim_matches('"').split('#').nth(1))
        .map(ToString::to_string)
        .or_else(|| soap::action_from_body(&body))
        .unwrap_or_default();
    tracing::debug!("SOAP request: {service}#{action}");

    match soap::handle(&ctx, &service, &action, &body).await {
        Ok(xml) => xml_response(xml),
        Err(error) => {
            tracing::warn!(
                "SOAP request failed: {service}#{action} ({}): {}",
                error.code,
                error.message
            );
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                [(header::CONTENT_TYPE, "text/xml; charset=\"utf-8\"")],
                soap::fault(&error),
            )
                .into_response()
        }
    }
}

async fn event_handler(
    State(ctx): State<Arc<DlnaContext>>,
    Path(service): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let service = normalize_service(&service);
    tracing::debug!("GENA request: {} {service}", method.as_str());

    match method.as_str() {
        "SUBSCRIBE" => {
            let timeout = headers
                .get("TIMEOUT")
                .and_then(|value| value.to_str().ok())
                .and_then(parse_timeout)
                .unwrap_or(config::GENA_DEFAULT_TIMEOUT_SECS);

            // 续订：只带 SID、不带 CALLBACK。
            if let Some(sid) = headers.get("SID").and_then(|value| value.to_str().ok()) {
                return match ctx.gena.renew(sid, timeout).await {
                    Some(timeout) => subscription_response(sid, timeout),
                    None => StatusCode::PRECONDITION_FAILED.into_response(),
                };
            }

            let Some(callback) = headers
                .get("CALLBACK")
                .and_then(|value| value.to_str().ok())
                .and_then(parse_callback)
            else {
                return StatusCode::PRECONDITION_FAILED.into_response();
            };
            let sid = ctx.gena.subscribe(service, callback, timeout).await;
            let gena = ctx.gena.clone();
            let runtime = ctx.runtime.clone();
            tokio::spawn(async move { gena.notify(&runtime).await });

            subscription_response(&sid, ctx.gena.timeout_for(&sid).await.unwrap_or(timeout))
        }
        "UNSUBSCRIBE" => {
            if let Some(sid) = headers.get("SID").and_then(|value| value.to_str().ok()) {
                ctx.gena.unsubscribe(sid).await;
            }
            StatusCode::OK.into_response()
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

fn subscription_response(sid: &str, timeout: u64) -> Response {
    let mut response = StatusCode::OK.into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(sid) {
        headers.insert(HeaderName::from_static("sid"), value);
    }
    if let Ok(value) = HeaderValue::from_str(&format!("Second-{timeout}")) {
        headers.insert(HeaderName::from_static("timeout"), value);
    }
    if let Ok(value) = HeaderValue::from_str(&format!(
        "{}/{} {}",
        config::APP_NAME,
        config::APP_VERSION,
        config::UPNP_VERSION
    )) {
        headers.insert(header::SERVER, value);
    }
    response
}

fn normalize_service(service: &str) -> String {
    service.trim().trim_end_matches(".xml").to_string()
}

fn parse_callback(value: &str) -> Option<Url> {
    let first = value
        .split('<')
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .unwrap_or_else(|| value.trim());
    Url::parse(first.trim())
        .ok()
        .filter(|url| url.scheme() == "http")
        .filter(|url| media::validate_target(url).is_ok())
}

fn parse_timeout(value: &str) -> Option<u64> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("Second-infinite") {
        return Some(config::GENA_DEFAULT_TIMEOUT_SECS);
    }
    value.strip_prefix("Second-")?.parse().ok()
}

fn xml_response(xml: String) -> Response {
    ([(header::CONTENT_TYPE, "text/xml; charset=\"utf-8\"")], xml).into_response()
}
