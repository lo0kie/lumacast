use std::collections::HashMap;

use roxmltree::{Document, Node};

use crate::application::TransportCommand;
use crate::config;
use url::Url;

use super::scpd;
use super::util::{format_dlna_time, parse_bool, parse_time, xml_escape};
use super::DlnaContext;

/// SOAP XML namespaces used by both successful responses and faults.
const SOAP_ENVELOPE_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const SOAP_ENCODING_NS: &str = "http://schemas.xmlsoap.org/soap/encoding/";
const UPNP_CONTROL_NS: &str = "urn:schemas-upnp-org:control-1-0";
/// DIDL-Lite 的默认命名空间；部分发送端把 `<title>` 直接放在它下面。
const DIDL_LITE_NS: &str = "urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/";
/// 标题更常见的命名空间（`<dc:title>`）。
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";

#[derive(Debug)]
pub struct SoapError {
    pub code: u16,
    pub message: String,
}

impl SoapError {
    fn invalid_action() -> Self {
        Self {
            code: 401,
            message: "Invalid Action".to_string(),
        }
    }

    fn invalid_args() -> Self {
        Self {
            code: 402,
            message: "Invalid Args".to_string(),
        }
    }

    fn action_failed(message: impl Into<String>) -> Self {
        Self {
            code: 501,
            message: message.into(),
        }
    }
}

/// 按本地名查找第一个元素；控制端的前缀并不统一，因此只比较命名空间与本地名。
fn element_named<'a, 'input>(
    document: &'a Document<'input>,
    namespaces: &[&str],
    name: &str,
) -> Option<Node<'a, 'input>> {
    document.descendants().find(|node| {
        node.is_element()
            && namespaces
                .iter()
                .any(|namespace| node.has_tag_name((*namespace, name)))
    })
}

/// SOAP 信封里的 `Body` 元素。
fn body_node<'a, 'input>(document: &'a Document<'input>) -> Option<Node<'a, 'input>> {
    element_named(document, &[SOAP_ENVELOPE_NS], "Body")
}

/// 信封里承载 action 的元素：`Body` 的第一个元素子节点。
fn body_action_node<'a, 'input>(document: &'a Document<'input>) -> Option<Node<'a, 'input>> {
    body_node(document)?
        .children()
        .find(|node| node.is_element())
}

pub fn action_from_body(body: &str) -> Option<String> {
    let document = Document::parse(body).ok()?;
    body_action_node(&document).map(|node| node.tag_name().name().to_string())
}

pub async fn handle(
    ctx: &DlnaContext,
    service: &str,
    action: &str,
    body: &str,
) -> Result<String, SoapError> {
    let args = parse_args(body);
    match service {
        config::SERVICE_AV_TRANSPORT => handle_av_transport(ctx, action, &args).await,
        config::SERVICE_RENDERING_CONTROL => handle_rendering_control(ctx, action, &args).await,
        config::SERVICE_CONNECTION_MANAGER => handle_connection_manager(action),
        _ => Err(SoapError::invalid_action()),
    }
}

fn parse_args(body: &str) -> HashMap<String, String> {
    let mut args = HashMap::new();
    let Ok(document) = Document::parse(body) else {
        return args;
    };
    let Some(action_node) = body_action_node(&document) else {
        return args;
    };
    for argument in action_node.children().filter(|node| node.is_element()) {
        args.insert(
            argument.tag_name().name().to_string(),
            argument.text().unwrap_or_default().trim().to_string(),
        );
    }
    args
}

/// getter 共用的会话字段，避免每个 getter 各自取快照、各自转义。
struct SessionFields {
    state: String,
    duration: String,
    position: String,
    uri: String,
    metadata: String,
    has_media: bool,
}

async fn session_fields(ctx: &DlnaContext) -> SessionFields {
    let session = ctx.runtime.session().await;
    SessionFields {
        state: session.state.dlna_name().to_string(),
        duration: format_dlna_time(session.duration_secs.unwrap_or(0.0)),
        position: format_dlna_time(session.position_secs),
        uri: xml_escape(session.uri.as_deref().unwrap_or("")),
        metadata: xml_escape(session.metadata.as_deref().unwrap_or("")),
        has_media: session.uri.is_some(),
    }
}

/// 写操作样板：执行传输命令，把运行时错误翻译成 SOAP 501，成功则回空响应。
async fn run_transport(
    ctx: &DlnaContext,
    action: &str,
    command: TransportCommand,
) -> Result<String, SoapError> {
    ctx.runtime
        .transport(command)
        .await
        .map_err(|_| SoapError::action_failed("播放器命令执行失败".to_string()))?;
    Ok(response(config::AVT_SERVICE_TYPE, action, ""))
}

async fn handle_av_transport(
    ctx: &DlnaContext,
    action: &str,
    args: &HashMap<String, String>,
) -> Result<String, SoapError> {
    // 接受的 action 以 SCPD 里的清单为唯一来源，避免两处各写一份裸字符串。
    if !scpd::AV_TRANSPORT_ACTIONS.contains(&action) {
        return Err(SoapError::invalid_action());
    }
    match action {
        "SetAVTransportURI" => {
            let uri = args.get("CurrentURI").cloned().unwrap_or_default();
            if uri.trim().is_empty() {
                return Err(SoapError::invalid_args());
            }
            let Ok(url) = Url::parse(uri.trim()) else {
                return Err(SoapError::invalid_args());
            };
            if !matches!(url.scheme(), "http" | "https") {
                return Err(SoapError::invalid_args());
            }
            let metadata = args
                .get("CurrentURIMetaData")
                .cloned()
                .filter(|value| !value.trim().is_empty());
            let title = metadata.as_deref().and_then(parse_didl_title);
            ctx.runtime
                .set_media(uri, metadata, title)
                .await
                .map_err(|_| SoapError::action_failed("无法设置媒体".to_string()))?;
            // 目标沿用浏览器接收页时，页面可能在上一段视频结束后已经关掉；
            // 没有页面就没人播放，所以这里把页面重新拉起来。
            ctx.present_receiver_page().await;
            Ok(response(config::AVT_SERVICE_TYPE, action, ""))
        }
        "Play" => {
            if let Some(speed) = args
                .get("Speed")
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|speed| speed.is_finite())
            {
                if let Err(error) =
                    run_transport(ctx, action, TransportCommand::Speed { speed }).await
                {
                    tracing::warn!("Play 的 Speed 参数执行失败，继续播放：{:?}", error);
                }
            }
            run_transport(ctx, action, TransportCommand::Play).await
        }
        "Pause" => run_transport(ctx, action, TransportCommand::Pause).await,
        "Stop" => run_transport(ctx, action, TransportCommand::Stop).await,
        "Seek" => {
            let unit = args.get("Unit").map(String::as_str).unwrap_or("REL_TIME");
            if unit != "REL_TIME" && unit != "ABS_TIME" {
                return Err(SoapError::invalid_args());
            }
            let target = args.get("Target").map(String::as_str).unwrap_or("0");
            let position = parse_time(target).ok_or_else(SoapError::invalid_args)?;
            if unit == "REL_TIME" && position < 0.0 {
                return Err(SoapError::invalid_args());
            }
            run_transport(
                ctx,
                action,
                TransportCommand::Seek {
                    position_secs: position.max(0.0),
                },
            )
            .await
        }
        "SetNextAVTransportURI" => Err(SoapError::action_failed("不支持设置下一个播放地址")),
        "GetTransportInfo" => {
            let fields = session_fields(ctx).await;
            let body = format!(
                "<CurrentTransportState>{state}</CurrentTransportState><CurrentTransportStatus>OK</CurrentTransportStatus><CurrentSpeed>1</CurrentSpeed>",
                state = fields.state,
            );
            Ok(response(config::AVT_SERVICE_TYPE, action, &body))
        }
        "GetPositionInfo" => {
            let fields = session_fields(ctx).await;
            let body = format!(
                "<Track>1</Track><TrackDuration>{duration}</TrackDuration><TrackMetaData>{metadata}</TrackMetaData><TrackURI>{uri}</TrackURI><RelTime>{position}</RelTime><AbsTime>{position}</AbsTime><RelCount>0</RelCount><AbsCount>0</AbsCount>",
                duration = fields.duration,
                metadata = fields.metadata,
                uri = fields.uri,
                position = fields.position
            );
            Ok(response(config::AVT_SERVICE_TYPE, action, &body))
        }
        "GetMediaInfo" => {
            let fields = session_fields(ctx).await;
            let medium = if fields.has_media { "NETWORK" } else { "NONE" };
            let body = format!(
                "<NrTracks>1</NrTracks><MediaDuration>{duration}</MediaDuration><CurrentURI>{uri}</CurrentURI><CurrentURIMetaData>{metadata}</CurrentURIMetaData><NextURI></NextURI><NextURIMetaData></NextURIMetaData><PlayMedium>{medium}</PlayMedium><RecordMedium>NOT_IMPLEMENTED</RecordMedium><WriteStatus>NOT_IMPLEMENTED</WriteStatus>",
                duration = fields.duration,
                uri = fields.uri,
                metadata = fields.metadata
            );
            Ok(response(config::AVT_SERVICE_TYPE, action, &body))
        }
        "GetTransportSettings" => Ok(response(
            config::AVT_SERVICE_TYPE,
            action,
            "<PlayMode>NORMAL</PlayMode><RecQualityMode>NOT_IMPLEMENTED</RecQualityMode>",
        )),
        "GetDeviceCapabilities" => Ok(response(
            config::AVT_SERVICE_TYPE,
            action,
            "<PlayMedia>NETWORK</PlayMedia><RecMedia>NOT_IMPLEMENTED</RecMedia><RecQualityModes>NOT_IMPLEMENTED</RecQualityModes>",
        )),
        "GetCurrentTransportActions" => Ok(response(
            config::AVT_SERVICE_TYPE,
            action,
            "<Actions>Play,Pause,Stop,Seek</Actions>",
        )),
        _ => Err(SoapError::invalid_action()),
    }
}

async fn handle_rendering_control(
    ctx: &DlnaContext,
    action: &str,
    args: &HashMap<String, String>,
) -> Result<String, SoapError> {
    if !scpd::RENDERING_CONTROL_ACTIONS.contains(&action) {
        return Err(SoapError::invalid_action());
    }
    match action {
        "GetVolume" => {
            let volume = ctx.runtime.volume();
            Ok(response(
                config::RCS_SERVICE_TYPE,
                action,
                &format!("<CurrentVolume>{volume}</CurrentVolume>"),
            ))
        }
        "SetVolume" => {
            let volume = args
                .get("DesiredVolume")
                .and_then(|value| value.parse::<u8>().ok())
                .filter(|volume| *volume <= config::MAX_VOLUME)
                .ok_or_else(SoapError::invalid_args)?;
            ctx.runtime
                .transport(TransportCommand::Volume { volume })
                .await
                .map_err(|_| SoapError::action_failed("音量命令执行失败"))?;
            Ok(response(config::RCS_SERVICE_TYPE, action, ""))
        }
        "GetMute" => {
            let muted = ctx.runtime.muted();
            Ok(response(
                config::RCS_SERVICE_TYPE,
                action,
                &format!("<CurrentMute>{}</CurrentMute>", u8::from(muted)),
            ))
        }
        "SetMute" => {
            let muted = args
                .get("DesiredMute")
                .map(|value| parse_bool(value))
                .ok_or_else(SoapError::invalid_args)?;
            ctx.runtime
                .transport(TransportCommand::Mute { muted })
                .await
                .map_err(|_| SoapError::action_failed("静音命令执行失败"))?;
            Ok(response(config::RCS_SERVICE_TYPE, action, ""))
        }
        "ListPresets" => Ok(response(
            config::RCS_SERVICE_TYPE,
            action,
            "<CurrentPresetNameList>FactoryDefaults</CurrentPresetNameList>",
        )),
        "SelectPreset" => Err(SoapError::action_failed("不支持预设")),
        _ => Err(SoapError::invalid_action()),
    }
}

fn handle_connection_manager(action: &str) -> Result<String, SoapError> {
    if !scpd::CONNECTION_MANAGER_ACTIONS.contains(&action) {
        return Err(SoapError::invalid_action());
    }
    match action {
        "GetProtocolInfo" => Ok(response(
            config::CM_SERVICE_TYPE,
            action,
            &format!(
                "<Source></Source><Sink>{}</Sink>",
                xml_escape(config::SINK_PROTOCOL_INFO)
            ),
        )),
        "GetCurrentConnectionIDs" => Ok(response(
            config::CM_SERVICE_TYPE,
            action,
            "<ConnectionIDs>0</ConnectionIDs>",
        )),
        "GetCurrentConnectionInfo" => Ok(response(
            config::CM_SERVICE_TYPE,
            action,
            "<RcsID>0</RcsID><AVTransportID>0</AVTransportID><ProtocolInfo></ProtocolInfo><PeerConnectionManager></PeerConnectionManager><PeerConnectionID>-1</PeerConnectionID><Direction>Input</Direction><Status>OK</Status>",
        )),
        _ => Err(SoapError::invalid_action()),
    }
}

fn response(service_type: &str, action: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="{envelope_ns}" s:encodingStyle="{encoding_ns}"><s:Body><u:{action}Response xmlns:u="{service_type}">{body}</u:{action}Response></s:Body></s:Envelope>"#,
        envelope_ns = SOAP_ENVELOPE_NS,
        encoding_ns = SOAP_ENCODING_NS
    )
}

pub fn fault(error: &SoapError) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="{envelope_ns}" s:encodingStyle="{encoding_ns}"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="{control_ns}"><errorCode>{code}</errorCode><errorDescription>{message}</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#,
        envelope_ns = SOAP_ENVELOPE_NS,
        encoding_ns = SOAP_ENCODING_NS,
        control_ns = UPNP_CONTROL_NS,
        code = error.code,
        message = xml_escape(&error.message)
    )
}

fn parse_didl_title(metadata: &str) -> Option<String> {
    let document = Document::parse(metadata).ok()?;
    element_named(&document, &[DC_NS, DIDL_LITE_NS], "title")
        .and_then(|node| node.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;

    use super::*;
    use crate::application::ports::{EventSink, ExternalLauncher, MediaPlayer, MediaPlayerFactory};
    use crate::application::AppStatus;
    use crate::domain::{DomainEvent, PlayerAdapter, Settings};
    use crate::infrastructure::player::MockPlayer;

    struct NullSink;

    impl EventSink for NullSink {
        fn emit(&self, _event: &DomainEvent) {}
        fn emit_status(&self, _status: &AppStatus) {}
    }

    struct NullLauncher;

    impl ExternalLauncher for NullLauncher {
        fn open(&self, _target: &str) -> Result<(), String> {
            Ok(())
        }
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

    fn context() -> Arc<crate::infrastructure::dlna::DlnaContext> {
        use crate::infrastructure::dlna::{gena, relay::StreamRelay};
        let runtime = Arc::new(crate::application::Runtime::new(
            Settings::default(),
            Arc::new(MockFactory),
            Arc::new(NullSink),
            "uuid:test".to_string(),
        ));
        Arc::new(crate::infrastructure::dlna::DlnaContext {
            runtime,
            udn: "uuid:test".to_string(),
            boot_id: 1,
            port: 38080,
            local_ip: std::net::Ipv4Addr::new(192, 168, 0, 101),
            gena: Arc::new(gena::GenaHub::new()),
            relay: Arc::new(StreamRelay::new()),
            launcher: Arc::new(NullLauncher),
            receiver_seen: std::sync::Mutex::new(None),
        })
    }

    const ENVELOPE: &str = r#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <u:SetAVTransportURI xmlns:u="urn:schemas-upnp-org:service:AVTransport:1">
      <InstanceID>0</InstanceID>
      <CurrentURI>http://192.168.0.2:8000/movie.mp4</CurrentURI>
      <CurrentURIMetaData>&lt;DIDL-Lite&gt;&lt;item&gt;&lt;title&gt;Demo&lt;/title&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</CurrentURIMetaData>
    </u:SetAVTransportURI>
  </s:Body>
</s:Envelope>"#;

    #[test]
    fn reads_action_from_envelope() {
        assert_eq!(
            action_from_body(ENVELOPE).as_deref(),
            Some("SetAVTransportURI")
        );
        assert_eq!(action_from_body("not xml"), None);
    }

    #[test]
    fn parses_action_arguments() {
        let args = parse_args(ENVELOPE);
        assert_eq!(args.get("InstanceID").map(String::as_str), Some("0"));
        assert_eq!(
            args.get("CurrentURI").map(String::as_str),
            Some("http://192.168.0.2:8000/movie.mp4")
        );
        assert!(args.contains_key("CurrentURIMetaData"));
    }

    #[test]
    fn parses_didl_title_with_namespaces() {
        let metadata = r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item><dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">  夏日影片  </dc:title></item></DIDL-Lite>"#;
        assert_eq!(parse_didl_title(metadata).as_deref(), Some("夏日影片"));
        assert_eq!(parse_didl_title("<DIDL-Lite/>"), None);
        assert_eq!(parse_didl_title("broken"), None);
    }

    #[tokio::test]
    async fn rejects_actions_missing_from_the_service_list() {
        let ctx = context();
        let args = HashMap::new();

        let error = handle_av_transport(&ctx, "BogusAction", &args)
            .await
            .expect_err("unknown action must be rejected");
        assert_eq!(error.code, 401);
        assert_eq!(
            handle_rendering_control(&ctx, "BogusAction", &args)
                .await
                .expect_err("unknown action must be rejected")
                .code,
            401
        );
        assert_eq!(
            handle_connection_manager("BogusAction")
                .expect_err("unknown action must be rejected")
                .code,
            401
        );
    }

    /// SCPD 清单里列出的每个 action 都必须真的被 handler 接住（不能落到
    /// `invalid_action` 的兜底分支），否则广播出去的 SCPD 就是谎报能力。
    #[tokio::test]
    async fn every_listed_action_reaches_a_handler_branch() {
        let ctx = context();
        let args = HashMap::new();

        for action in scpd::AV_TRANSPORT_ACTIONS {
            let code = handle_av_transport(&ctx, action, &args)
                .await
                .err()
                .map(|error| error.code);
            assert_ne!(code, Some(401), "AVTransport {action} 没有对应分支");
        }
        for action in scpd::RENDERING_CONTROL_ACTIONS {
            let code = handle_rendering_control(&ctx, action, &args)
                .await
                .err()
                .map(|error| error.code);
            assert_ne!(code, Some(401), "RenderingControl {action} 没有对应分支");
        }
        for action in scpd::CONNECTION_MANAGER_ACTIONS {
            let code = handle_connection_manager(action)
                .err()
                .map(|error| error.code);
            assert_ne!(code, Some(401), "ConnectionManager {action} 没有对应分支");
        }
    }

    #[tokio::test]
    async fn keeps_accepting_actions_listed_in_the_service() {
        let ctx = context();
        let args = HashMap::new();

        let body = handle_av_transport(&ctx, "GetTransportSettings", &args)
            .await
            .expect("listed action must be handled");
        assert!(body.contains("<PlayMode>NORMAL</PlayMode>"));
        assert!(handle_rendering_control(&ctx, "ListPresets", &args)
            .await
            .is_ok());
        assert!(handle_connection_manager("GetCurrentConnectionIDs").is_ok());
    }

    /// 手机端（NLUpnpCast）实际发送的 DIDL-Lite：带 XML 声明、dc/upnp/dlna
    /// 命名空间和属性。标题必须能从这种真实负载里解析出来。
    #[test]
    fn parses_didl_title_from_a_phone_payload() {
        let metadata = r#"<?xml version="1.0"?><DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:dlna="urn:schemas-dlna-org:metadata-1-0/"><item id="be60ba8a" parentID="1" restricted="0"><dc:title>奥德赛|1080P</dc:title><upnp:artist>NLUpnpCast</upnp:artist><upnp:class>object.item.videoItem</upnp:class><dc:date>2026-12-06T10:43:01</dc:date><res protocolInfo="http-get:*:*/*:*" duration="00:00:00">https://example.com/index.m3u8</res></item></DIDL-Lite>"#;
        assert_eq!(parse_didl_title(metadata).as_deref(), Some("奥德赛|1080P"));
    }
}
