//! This Mac's addresses that a phone could reach it on: each IPv4 address of a network interface that is up, apart
//! from loopback and link-local ones. A Mac on Wi-Fi behind a VPN has both, and the phone may be on either side.

use std::net::{IpAddr, Ipv4Addr};

use nix::ifaddrs::getifaddrs;
use nix::net::if_::InterfaceFlags;

pub(super) fn addresses() -> Vec<IpAddr> {
    let Ok(interfaces) = getifaddrs() else {
        return Vec::new();
    };
    let mut found: Vec<IpAddr> = interfaces
        .filter(|i| {
            i.flags
                .contains(InterfaceFlags::IFF_UP | InterfaceFlags::IFF_RUNNING)
        })
        .filter_map(|i| Some(i.address?.as_sockaddr_in()?.ip()))
        .filter(reachable)
        .map(IpAddr::V4)
        .collect();
    found.dedup();
    found
}

fn reachable(ip: &Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
}
