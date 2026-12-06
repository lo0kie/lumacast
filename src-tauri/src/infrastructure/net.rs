use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use if_addrs::{IfAddr, Ifv4Addr};

#[derive(Debug, Clone)]
pub struct InterfaceInfo {
    pub name: String,
    pub ip: Ipv4Addr,
    pub netmask: Ipv4Addr,
}

pub fn ipv4_interfaces() -> Vec<InterfaceInfo> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.addr {
            IfAddr::V4(Ifv4Addr { ip, netmask, .. }) if !ip.is_loopback() => Some(InterfaceInfo {
                name: interface.name,
                ip,
                netmask,
            }),
            IfAddr::V4(_) | IfAddr::V6(_) => None,
        })
        .collect()
}

const LOCAL_IPS_TTL: Duration = Duration::from_secs(5);

/// Local IPv4 addresses with a short TTL cache. GENA NOTIFY and media proxy
/// validation call this several times per second; enumerating OS interfaces
/// on every call is needless syscall/alloc churn.
pub fn local_ipv4s() -> Vec<Ipv4Addr> {
    static CACHE: OnceLock<Mutex<(Instant, Vec<Ipv4Addr>)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new((Instant::now() - LOCAL_IPS_TTL, Vec::new())));
    let mut guard = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.0.elapsed() >= LOCAL_IPS_TTL {
        guard.0 = Instant::now();
        guard.1 = ipv4_interfaces()
            .into_iter()
            .map(|interface| interface.ip)
            .collect();
    }
    guard.1.clone()
}

pub fn primary_ipv4() -> Option<Ipv4Addr> {
    let interfaces = ipv4_interfaces();
    if interfaces.is_empty() {
        return default_route_ipv4();
    }

    interfaces
        .iter()
        .max_by_key(|interface| interface_score(interface))
        .map(|interface| interface.ip)
        .or_else(default_route_ipv4)
}

/// Addresses that are likely reachable from a phone on the same LAN.
/// Virtual adapters, proxy TUNs, and host-only bridges are filtered out.
pub fn lan_interfaces() -> Vec<InterfaceInfo> {
    let mut interfaces: Vec<InterfaceInfo> = ipv4_interfaces()
        .into_iter()
        .filter(|interface| interface.ip.is_private() && interface_score(interface) > 0)
        .collect();
    interfaces.sort_by_key(|interface| interface.ip);
    interfaces.dedup_by_key(|interface| interface.ip);
    interfaces
}

fn interface_score(interface: &InterfaceInfo) -> i32 {
    // Naming conventions differ per platform; address rules stay here.
    let mut score = crate::platform::interface_name_score(&interface.name);

    if interface.ip.is_private() {
        score += 30;
    }
    if interface.ip.octets()[0] == 192 && interface.ip.octets()[1] == 168 {
        score += 8;
    }

    score
}

/// Asks the OS which local address it would use for an outbound route.
/// A UDP `connect` does not send packets, so this stays offline-safe.
fn default_route_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(8, 8, 8, 8), 80)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        IpAddr::V4(_) | IpAddr::V6(_) => None,
    }
}

/// True when `peer` sits on the same subnet as `interface`.
pub fn same_subnet(interface: &InterfaceInfo, peer: Ipv4Addr) -> bool {
    let mask = u32::from(interface.netmask);
    (u32::from(peer) & mask) == (u32::from(interface.ip) & mask)
}

pub fn interface_names() -> Vec<String> {
    ipv4_interfaces()
        .into_iter()
        .map(|interface| format!("{} ({})", interface.name, interface.ip))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interface(name: &str, ip: [u8; 4]) -> InterfaceInfo {
        InterfaceInfo {
            name: name.to_string(),
            ip: Ipv4Addr::from(ip),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
        }
    }

    #[test]
    fn prefers_wifi_over_ethernet() {
        let wifi = interface("WLAN", [192, 168, 0, 101]);
        let ethernet = interface("Ethernet", [192, 168, 0, 102]);
        assert!(interface_score(&wifi) > interface_score(&ethernet));
    }

    #[test]
    fn penalizes_virtual_adapters() {
        let physical = interface("以太网", [192, 168, 0, 101]);
        let virtual_adapter = interface("vEthernet (WSL)", [192, 168, 56, 1]);
        assert!(interface_score(&virtual_adapter) < interface_score(&physical));
        assert!(interface_score(&virtual_adapter) <= 0);
    }

    #[test]
    fn penalizes_proxy_and_vpn_interfaces() {
        for name in ["Clash Tun", "WireGuard", "Tailscale"] {
            assert!(
                interface_score(&interface(name, [198, 18, 0, 1])) <= 0,
                "{name}"
            );
        }
    }
}
