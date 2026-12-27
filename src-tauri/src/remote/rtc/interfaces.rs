//! This Mac's addresses that a phone could reach it on: each IPv4 address of a network interface that is up, apart
//! from loopback and link-local ones. A Mac on Wi-Fi behind a VPN has both, and the phone may be on either side.

use std::net::{IpAddr, Ipv4Addr};

use nix::ifaddrs::getifaddrs;
use nix::net::if_::InterfaceFlags;

pub(super) fn addresses() -> Vec<IpAddr> {
    let Ok(interfaces) = getifaddrs() else { return Vec::new() };
    let mut found: Vec<IpAddr> = interfaces
        .filter(|i| i.flags.contains(InterfaceFlags::IFF_UP | InterfaceFlags::IFF_RUNNING))
        .filter_map(|i| Some(i.address?.as_sockaddr_in()?.ip()))
        .filter(reachable)
        .map(IpAddr::V4)
        .collect();
    found.dedup();
    found
}

/// Whether `ip` is an address on the internet, rather than on a private network or this Mac.
pub(super) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => reachable(&ip) && !ip.is_private() && !ip.is_multicast() && !ip.is_broadcast() && !(ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64),
        // This Mac answers on IPv4 only.
        IpAddr::V6(_) => false,
    }
}

fn reachable(ip: &Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
}
