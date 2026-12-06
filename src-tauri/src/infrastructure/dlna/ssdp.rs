use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use crate::config;
use crate::infrastructure::net;

use super::DlnaContext;

/// 单块网卡上的发送句柄。
///
/// 组播出口不能交给默认路由决定：Windows 上装了 Hyper-V、Docker、VPN 之后，
/// 默认组播出口常常是虚拟网卡，手机端就永远收不到通告。这里为每块局域网网卡
/// 各开一个 socket，用 `IP_MULTICAST_IF` 钉住出口，同时让 `LOCATION` 里的地址
/// 与出口网卡一致——否则控制端拿到的是一个它无法路由回去的 IP。
struct Sender {
    interface: net::InterfaceInfo,
    socket: UdpSocket,
}

pub struct SsdpServer {
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

impl SsdpServer {
    pub async fn start(ctx: Arc<DlnaContext>) -> std::io::Result<Self> {
        let listener = Arc::new(UdpSocket::from_std(create_listener()?)?);
        let senders = create_senders(&ctx)?;
        let shutdown = CancellationToken::new();
        let receiver = shutdown.child_token();
        let task = tokio::spawn(run(ctx, listener, senders, receiver));
        Ok(Self { shutdown, task })
    }

    pub async fn stop(self) {
        self.shutdown.cancel();
        let _ = self.task.await;
    }
}

/// 接收 M-SEARCH 的 socket：绑定 `0.0.0.0:1900`，并在每块网卡上加入组播组。
fn create_listener() -> std::io::Result<std::net::UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    crate::platform::prepare_ssdp_socket(&socket)?;
    socket.bind(
        &SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, config::SSDP_PORT)).into(),
    )?;

    let multicast = multicast_addr();
    let mut joined = 0_usize;
    for interface in net::ipv4_interfaces() {
        match socket.join_multicast_v4(&multicast, &interface.ip) {
            Ok(()) => joined += 1,
            Err(error) => warn!("failed to join SSDP multicast on {}: {error}", interface.ip),
        }
    }
    if joined == 0 {
        warn!("SSDP joined no multicast interface; only direct M-SEARCH may work");
    }

    // 接收 socket 不发送任何东西，`IP_MULTICAST_LOOP` 对它没有意义；
    // 真关掉反而会丢掉本机发出的 M-SEARCH（自测和同机控制端都受影响）。
    socket.set_nonblocking(true)?;
    Ok(socket.into())
}

/// 每块局域网网卡一个发送 socket，保证组播从该网卡出去。
fn create_senders(ctx: &DlnaContext) -> std::io::Result<Vec<Arc<Sender>>> {
    let mut interfaces = net::lan_interfaces();
    if interfaces.is_empty() {
        interfaces = net::ipv4_interfaces();
    }
    if !interfaces
        .iter()
        .any(|interface| interface.ip == ctx.local_ip)
    {
        // 兜底：即使网卡筛选把所有地址都过滤掉了，也要有一个出口。
        interfaces.push(net::InterfaceInfo {
            name: "primary".to_string(),
            ip: ctx.local_ip,
            netmask: Ipv4Addr::new(255, 255, 255, 0),
        });
    }

    let mut senders = Vec::new();
    for interface in interfaces {
        match sender_for(&interface) {
            Ok(sender) => senders.push(Arc::new(sender)),
            Err(error) => warn!("SSDP sender unavailable on {}: {error}", interface.ip),
        }
    }

    if senders.is_empty() {
        return Err(std::io::Error::other(
            "no usable LAN interface for SSDP announcements",
        ));
    }
    Ok(senders)
}

fn sender_for(interface: &net::InterfaceInfo) -> std::io::Result<Sender> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    crate::platform::prepare_ssdp_socket(&socket)?;
    // 绑定到具体网卡地址：单播回复的源地址才会落在控制端所在子网。
    socket.bind(&SocketAddr::V4(SocketAddrV4::new(interface.ip, 0)).into())?;
    socket.set_multicast_if_v4(&interface.ip)?;
    socket.set_multicast_loop_v4(false)?;
    socket.set_multicast_ttl_v4(config::SSDP_MULTICAST_TTL)?;
    socket.set_nonblocking(true)?;

    Ok(Sender {
        interface: interface.clone(),
        socket: UdpSocket::from_std(socket.into())?,
    })
}

fn multicast_addr() -> Ipv4Addr {
    // SSDP_MULTICAST 是受控常量，保证可解析；解析失败属于编码错误，直接 panic。
    config::SSDP_MULTICAST
        .parse()
        .expect("config::SSDP_MULTICAST must be a valid IPv4 address")
}

fn multicast_destination() -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(multicast_addr(), config::SSDP_PORT))
}

async fn run(
    ctx: Arc<DlnaContext>,
    listener: Arc<UdpSocket>,
    senders: Vec<Arc<Sender>>,
    shutdown: CancellationToken,
) {
    let gate = Arc::new(MsearchGate::new(config::SSDP_MSEARCH_MAX_CONCURRENCY));
    let advert = Arc::new(Advertisement::from_context(&ctx));
    let alive_senders = senders.clone();
    let alive_advert = advert.clone();
    let alive_shutdown = shutdown.child_token();
    let alive_task_shutdown = alive_shutdown.clone();
    let alive_task = tokio::spawn(async move {
        // 启动时连发几轮：控制端常常在程序启动后的瞬间扫描，单发一封很容易丢。
        for _ in 0..config::SSDP_ALIVE_BURST {
            send_alive(&alive_senders, &alive_advert).await;
            tokio::select! {
                _ = alive_task_shutdown.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_millis(config::SSDP_ALIVE_BURST_GAP_MS)) => {}
            }
        }

        loop {
            tokio::select! {
                _ = alive_task_shutdown.cancelled() => break,
                _ = tokio::time::sleep(Duration::from_secs(config::SSDP_NOTIFY_INTERVAL_SECS)) => {
                    send_alive(&alive_senders, &alive_advert).await;
                }
            }
        }
    });

    let mut buffer = [0u8; config::SSDP_BUFFER_SIZE];
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                send_byebye(&senders, &advert).await;
                break;
            }
            result = listener.recv_from(&mut buffer) => {
                match result {
                    Ok((length, source)) => {
                        let request = String::from_utf8_lossy(&buffer[..length]).to_string();
                        debug!("SSDP datagram {length}B from {source}: {}", request.lines().next().unwrap_or_default());
                        if is_msearch(&request) && is_discover(&request) && has_supported_target(&advert, &request) {
                            let Some(permit) = gate.try_enter(source.ip()) else {
                                debug!("dropping rate-limited or saturated M-SEARCH from {source}");
                                continue;
                            };
                            let advert = advert.clone();
                            let senders = senders.clone();
                            tokio::spawn(async move {
                                let _permit = permit;
                                handle_msearch(&senders, &advert, &request, source).await;
                            });
                        }
                    }
                    Err(error) => debug!("SSDP receive error: {error}"),
                }
            }
        }
    }

    alive_shutdown.cancel();
    let _ = alive_task.await;
}

/// Bounds detached M-SEARCH work and prevents a single peer from turning the
/// renderer into a fast UDP reflector.
struct MsearchGate {
    permits: Arc<Semaphore>,
    last_seen: Mutex<HashMap<IpAddr, Instant>>,
}

impl MsearchGate {
    fn new(limit: usize) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(limit)),
            last_seen: Mutex::new(HashMap::new()),
        }
    }

    fn try_enter(&self, source: IpAddr) -> Option<OwnedSemaphorePermit> {
        // Take the permit first: when saturated, a spoofed-source flood must
        // not even touch the rate-limit map.
        let permit = self.permits.clone().try_acquire_owned().ok()?;
        let now = Instant::now();
        {
            let mut last_seen = super::util::lock_unpoisoned(&self.last_seen);
            last_seen.retain(|_, seen| {
                now.duration_since(*seen) < Duration::from_secs(config::SSDP_MAX_AGE_SECS as u64)
            });
            // Refusing new peers once the table is full would let a
            // spoofed-source flood lock legitimate control points out for the
            // whole retention window. Evict the oldest instead.
            if !last_seen.contains_key(&source)
                && last_seen.len() >= config::SSDP_MSEARCH_MAX_TRACKED_SOURCES
            {
                if let Some(oldest) = last_seen
                    .iter()
                    .min_by_key(|(_, seen)| **seen)
                    .map(|(ip, _)| *ip)
                {
                    last_seen.remove(&oldest);
                }
            }
            if let Some(seen) = last_seen.get(&source) {
                if now.duration_since(*seen)
                    < Duration::from_millis(config::SSDP_MSEARCH_MIN_INTERVAL_MS)
                {
                    return None;
                }
            }
            last_seen.insert(source, now);
        }
        Some(permit)
    }
}

/// 控制端的首个报文不保证首字母大写、也不保证没有前导空行，
/// 按字符串前缀硬匹配会直接丢掉这些请求。
fn is_msearch(request: &str) -> bool {
    request
        .trim_start()
        .get(..8)
        .is_some_and(|method| method.eq_ignore_ascii_case("M-SEARCH"))
}

fn is_discover(request: &str) -> bool {
    header(request, "MAN").is_some_and(|value| value.to_ascii_lowercase().contains("ssdp:discover"))
}

fn has_supported_target(advert: &Advertisement, request: &str) -> bool {
    let target = header(request, "ST").unwrap_or("ssdp:all");
    !advert.matching_targets(target).is_empty()
}

/// 通告里用到的设备信息。抽成独立结构，便于脱离 `Runtime` 测试应答路径。
#[derive(Clone)]
struct Advertisement {
    port: u16,
    boot_id: u32,
    targets: Arc<[Target]>,
}

#[derive(Clone)]
struct Target {
    value: String,
    usn: String,
}

impl Advertisement {
    fn from_context(ctx: &DlnaContext) -> Self {
        Self::new(ctx.udn.clone(), ctx.port, ctx.boot_id)
    }

    fn new(udn: String, port: u16, boot_id: u32) -> Self {
        let targets = advertised_targets(&udn)
            .into_iter()
            .map(|value| Target {
                usn: usn_for(&udn, &value),
                value,
            })
            .collect();
        Self {
            port,
            boot_id,
            targets,
        }
    }

    fn location(&self, address: Ipv4Addr) -> String {
        format!("http://{address}:{}{}", self.port, config::DESCRIPTION_PATH)
    }

    fn matching_targets(&self, search_target: &str) -> Vec<&Target> {
        if search_target.trim().eq_ignore_ascii_case("ssdp:all") {
            return self.targets.iter().collect();
        }
        self.targets
            .iter()
            .filter(|target| target.value.eq_ignore_ascii_case(search_target.trim()))
            .collect()
    }
}

async fn handle_msearch(
    senders: &[Arc<Sender>],
    advert: &Advertisement,
    request: &str,
    source: SocketAddr,
) {
    let search_target = header(request, "ST").unwrap_or("ssdp:all");
    let targets = advert.matching_targets(search_target);
    if targets.is_empty() {
        return;
    }

    tokio::time::sleep(mx_delay(request)).await;

    // 用与控制端同子网的网卡回复，源地址才对得上。
    let Some(sender) = pick_sender(senders, source) else {
        return;
    };
    let location = advert.location(sender.interface.ip);

    for target in targets {
        let response =
            format_msearch_response(advert.boot_id, &target.value, &target.usn, &location);
        let sent = sender.socket.send_to(response.as_bytes(), source).await;
        if let Err(error) = sent {
            debug!("SSDP response error on {}: {error}", sender.interface.ip);
        }
    }
}

/// 优先选与控制端同子网的网卡，其次精确匹配，最后退回第一块。
fn pick_sender(senders: &[Arc<Sender>], source: SocketAddr) -> Option<&Arc<Sender>> {
    let SocketAddr::V4(source) = source else {
        return None;
    };
    let peer = *source.ip();

    senders
        .iter()
        .find(|sender| within_subnet(&sender.interface, peer))
        .or_else(|| senders.iter().find(|sender| sender.interface.ip == peer))
        // 跨子网的控制端没有任何同网段候选，退回第一块网卡至少能回包。
        .or_else(|| senders.first())
}

fn within_subnet(interface: &net::InterfaceInfo, peer: Ipv4Addr) -> bool {
    net::same_subnet(interface, peer)
}

async fn send_alive(senders: &[Arc<Sender>], advert: &Advertisement) {
    let destination = multicast_destination();

    for sender in senders {
        let location = advert.location(sender.interface.ip);
        for target in advert.targets.iter() {
            let message = format_notify(
                advert.boot_id,
                &target.value,
                &target.usn,
                Some(&location),
                "ssdp:alive",
            );
            let _ = sender.socket.send_to(message.as_bytes(), destination).await;
        }
    }
}

async fn send_byebye(senders: &[Arc<Sender>], advert: &Advertisement) {
    let destination = multicast_destination();

    for sender in senders {
        for target in advert.targets.iter() {
            let message = format_notify(
                advert.boot_id,
                &target.value,
                &target.usn,
                None,
                "ssdp:byebye",
            );
            let _ = sender.socket.send_to(message.as_bytes(), destination).await;
        }
    }
}

fn advertised_targets(udn: &str) -> Vec<String> {
    let uuid = udn.trim_start_matches("uuid:");
    let uuid_target = format!("uuid:{uuid}");
    vec![
        "upnp:rootdevice".to_string(),
        uuid_target,
        config::DEVICE_TYPE.to_string(),
        config::AVT_SERVICE_TYPE.to_string(),
        config::RCS_SERVICE_TYPE.to_string(),
        config::CM_SERVICE_TYPE.to_string(),
    ]
}

fn usn_for(udn: &str, target: &str) -> String {
    if target.starts_with("uuid:") {
        target.to_string()
    } else {
        format!("{udn}::{target}")
    }
}

/// 控制端的 `MX` 是它能等待的最长秒数，回复必须落在这个窗口内。
fn mx_delay(request: &str) -> Duration {
    let mx = header(request, "MX")
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(1);
    let window = mx
        .saturating_mul(1000)
        .min(config::SSDP_MSEARCH_MAX_DELAY_MS);
    if window == 0 {
        Duration::ZERO
    } else {
        Duration::from_millis(fastrand::u64(0..=window))
    }
}

fn format_msearch_response(boot_id: u32, target: &str, usn: &str, location: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age={}\r\nDATE: {}\r\nEXT:\r\nLOCATION: {location}\r\nSERVER: {}\r\nST: {target}\r\nUSN: {usn}\r\nBOOTID.UPNP.ORG: {boot_id}\r\nCONFIGID.UPNP.ORG: 1\r\n\r\n",
        config::SSDP_MAX_AGE_SECS,
        http_date(),
        server_header()
    )
}

fn format_notify(
    boot_id: u32,
    target: &str,
    usn: &str,
    location: Option<&str>,
    nts: &str,
) -> String {
    let mut message = format!(
        "NOTIFY * HTTP/1.1\r\nHOST: {}:{}\r\n",
        config::SSDP_MULTICAST,
        config::SSDP_PORT
    );
    if let Some(location) = location {
        message.push_str(&format!(
            "CACHE-CONTROL: max-age={}\r\nLOCATION: {location}\r\n",
            config::SSDP_MAX_AGE_SECS
        ));
    }
    message.push_str(&format!(
        "NT: {target}\r\nNTS: {nts}\r\nSERVER: {}\r\nUSN: {usn}\r\nBOOTID.UPNP.ORG: {boot_id}\r\nCONFIGID.UPNP.ORG: 1\r\n\r\n",
        server_header()
    ));
    message
}

fn server_header() -> &'static str {
    static HEADER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HEADER
        .get_or_init(|| {
            format!(
                "{}/1.0 {upnp_version} {}/{}",
                std::env::consts::OS,
                config::APP_NAME,
                config::APP_VERSION,
                upnp_version = config::UPNP_VERSION
            )
        })
        .as_str()
}

fn http_date() -> String {
    let formatted = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc2822)
        .unwrap_or_default();
    match formatted.strip_suffix(" +0000") {
        Some(base) => format!("{base} GMT"),
        None => formatted,
    }
}

fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    // 请求行不含冒号，`split_once` 会自然跳过；不依赖行号，前导空行也无影响。
    request.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case(name) {
            Some(value.trim())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UDN: &str = "uuid:12345678-1234-1234-1234-123456789abc";

    fn interface(name: &str, ip: [u8; 4], mask: [u8; 4]) -> net::InterfaceInfo {
        net::InterfaceInfo {
            name: name.to_string(),
            ip: Ipv4Addr::from(ip),
            netmask: Ipv4Addr::from(mask),
        }
    }

    fn advert() -> Advertisement {
        Advertisement::new(UDN.to_string(), 38080, 1)
    }

    /// 应答路径按通告里登记的规范名回 `ST`，所以断言比的是规范名而不是
    /// 控制端发来的大小写。
    fn matching(advert: &Advertisement, search_target: &str) -> Vec<String> {
        advert
            .matching_targets(search_target)
            .into_iter()
            .map(|target| target.value.clone())
            .collect()
    }

    #[test]
    fn ssdp_all_lists_every_target() {
        let advert = advert();
        let targets = matching(&advert, "ssdp:all");
        assert_eq!(targets.len(), 6);
        assert!(targets.contains(&"upnp:rootdevice".to_string()));
        assert!(targets.contains(&config::DEVICE_TYPE.to_string()));
        assert!(targets.contains(&UDN.to_string()));
        // 只匹配具体目标时不应把整份清单回出去。
        assert!(matching(&advert, "ssdp:all-but-one").is_empty());
    }

    #[test]
    fn specific_target_is_matched_case_insensitively() {
        let advert = advert();
        let targets = matching(&advert, "URN:SCHEMAS-UPNP-ORG:DEVICE:MEDIARENDERER:1");
        assert_eq!(targets, vec![config::DEVICE_TYPE]);

        assert_eq!(matching(&advert, UDN), vec![UDN]);
        assert!(matching(&advert, "urn:unknown").is_empty());
    }

    #[test]
    fn usn_uses_uuid_only_for_device_uuid_target() {
        assert_eq!(usn_for(UDN, UDN), UDN);
        assert_eq!(
            usn_for(UDN, "upnp:rootdevice"),
            format!("{UDN}::upnp:rootdevice")
        );
    }

    #[test]
    fn reads_case_insensitive_headers() {
        let request = "M-SEARCH * HTTP/1.1\r\nHost: 239.255.255.250:1900\r\nman: \"ssdp:discover\"\r\nst: ssdp:all\r\n\r\n";
        assert_eq!(header(request, "MAN"), Some("\"ssdp:discover\""));
        assert_eq!(header(request, "ST"), Some("ssdp:all"));
        assert_eq!(header(request, "Missing"), None);
    }

    #[test]
    fn subnet_match_uses_netmask() {
        let lan = interface("Ethernet", [192, 168, 1, 10], [255, 255, 255, 0]);
        assert!(within_subnet(&lan, Ipv4Addr::new(192, 168, 1, 77)));
        assert!(!within_subnet(&lan, Ipv4Addr::new(192, 168, 2, 77)));

        // /16 的网卡应该覆盖同 /16 下的所有地址。
        let wide = interface("WLAN", [10, 10, 0, 5], [255, 255, 0, 0]);
        assert!(within_subnet(&wide, Ipv4Addr::new(10, 10, 200, 9)));
        assert!(!within_subnet(&wide, Ipv4Addr::new(10, 11, 200, 9)));
    }

    #[test]
    fn mx_delay_is_capped() {
        let request = "M-SEARCH * HTTP/1.1\r\nMX: 120\r\n\r\n";
        assert!(mx_delay(request) <= Duration::from_millis(config::SSDP_MSEARCH_MAX_DELAY_MS));
    }

    #[test]
    fn detects_msearch_regardless_of_case_and_leading_blank_lines() {
        assert!(is_msearch("M-SEARCH * HTTP/1.1\r\n\r\n"));
        assert!(is_msearch("m-search * HTTP/1.1\r\n\r\n"));
        assert!(is_msearch("\r\nM-SEARCH * HTTP/1.1\r\n\r\n"));
        assert!(!is_msearch("NOTIFY * HTTP/1.1\r\n\r\n"));
        assert!(!is_msearch("M-SEA"));
    }

    #[test]
    fn msearch_gate_limits_concurrency_and_repeat_rate() {
        let gate = MsearchGate::new(2);
        let first = gate.try_enter(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)));
        let second = gate.try_enter(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 11)));
        let saturated = gate.try_enter(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 12)));
        assert!(first.is_some());
        assert!(second.is_some());
        assert!(saturated.is_none());

        drop(first);
        drop(second);
        let repeated = gate.try_enter(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)));
        assert!(repeated.is_none(), "same source must be rate limited");
    }

    #[test]
    fn notify_carries_boot_id_and_location() {
        let message = format_notify(
            12_345,
            "upnp:rootdevice",
            &format!("{UDN}::upnp:rootdevice"),
            Some("http://192.168.0.101:38080/description.xml"),
            "ssdp:alive",
        );
        assert!(message.starts_with("NOTIFY * HTTP/1.1\r\n"));
        assert!(message.contains("BOOTID.UPNP.ORG: 12345\r\n"));
        assert!(message.contains("LOCATION: http://192.168.0.101:38080/description.xml"));
        assert!(message.contains("CACHE-CONTROL: max-age=90"));
    }

    #[test]
    fn byebye_omits_location() {
        let message = format_notify(1, "upnp:rootdevice", UDN, None, "ssdp:byebye");
        assert!(!message.contains("LOCATION"));
        assert!(message.contains("NTS: ssdp:byebye"));
    }

    /// 验证监听 socket 真的能收到同主机发来的组播 M-SEARCH。
    /// 这条链路是「搜不到设备」最常见的失败点，不能只靠代码审阅。
    #[test]
    fn multicast_listener_receives_msearch() {
        let listener = create_listener().unwrap();
        listener
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();

        let Some(interface) = net::ipv4_interfaces().into_iter().next() else {
            return;
        };

        let sender = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).unwrap();
        sender
            .bind(&SocketAddr::V4(SocketAddrV4::new(interface.ip, 0)).into())
            .unwrap();
        sender.set_multicast_if_v4(&interface.ip).unwrap();
        sender.set_multicast_loop_v4(true).unwrap();
        sender.set_multicast_ttl_v4(1).unwrap();

        let request =
            "M-SEARCH * HTTP/1.1\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: ssdp:all\r\n\r\n";
        let sent = sender.send_to(request.as_bytes(), &multicast_destination().into());
        if sent.is_err() {
            // 没有可用多播路由的 CI 环境直接跳过。
            return;
        }

        let mut buffer = [0u8; 1024];
        let (length, _) = listener
            .recv_from(&mut buffer)
            .expect("no M-SEARCH received");
        let received = String::from_utf8_lossy(&buffer[..length]).to_string();
        assert!(is_msearch(&received), "unexpected datagram: {received}");
    }

    /// 端到端覆盖应答路径：起一个监听组播的 socket，再让 `handle_msearch`
    /// 从另一块 socket 回包，确认控制端能拿到合法的 200 OK。
    #[tokio::test]
    async fn handle_msearch_replies_to_the_source() {
        let Some(interface) = net::lan_interfaces()
            .into_iter()
            .next()
            .or_else(|| net::ipv4_interfaces().into_iter().next())
        else {
            return;
        };

        let control = std::net::UdpSocket::bind((interface.ip, 0)).unwrap();
        control
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let source = control.local_addr().unwrap();

        let sender = sender_for(&interface).unwrap();
        let advert = Advertisement::new(UDN.to_string(), 38080, 7);

        handle_msearch(
            &[Arc::new(sender)],
            &advert,
            "M-SEARCH * HTTP/1.1\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: ssdp:all\r\n\r\n",
            source,
        )
        .await;

        let mut buffer = [0u8; 2048];
        let (length, _) = control.recv_from(&mut buffer).expect("no M-SEARCH reply");
        let reply = String::from_utf8_lossy(&buffer[..length]).to_string();

        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.contains("BOOTID.UPNP.ORG: 7\r\n"));
        assert!(reply.contains(&format!(
            "LOCATION: http://{}:38080/description.xml",
            interface.ip
        )));
    }
}
