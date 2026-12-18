//! Finding this Mac's Tailscale address, and checking it every `RECHECK`.

use super::*;

/// Calls `refresh` every `RECHECK` for as long as the app runs. While phone access is off that is one database read.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        let _ = refresh(&app);
        std::thread::sleep(RECHECK);
    });
}

/// This Mac's Tailscale address. None when Tailscale is not up; an error when it cannot be confirmed.
/// Other VPNs (NetBird, for one) also put 100.64.0.0/10 addresses on `utun` interfaces, so a candidate found there
/// is bound only once Tailscale's command-line tool names it. `confirmed`, the address already listened on, is
/// kept without asking again, since the tool takes about a second and this runs every `RECHECK`.
pub(super) fn tailscale_ip(confirmed: Option<Ipv4Addr>) -> Result<Option<Ipv4Addr>, String> {
    let candidates = utun_cgnat_ips();
    if candidates.is_empty() {
        return Ok(None);
    }
    if confirmed.is_some_and(|ip| candidates.contains(&ip)) {
        return Ok(confirmed);
    }
    let out = tailscale(&["ip", "-4"]).map_err(|e| format!("Harness is not listening for the phone: it could not confirm this Mac's Tailscale address. {e}"))?;
    let ip: Ipv4Addr = out.trim().parse().map_err(|_| {
        format!(
            "Tailscale's command-line tool gave no IPv4 address: {}",
            out.trim()
        )
    })?;
    // Not on an interface: Tailscale is stopped and the candidates belong to another VPN.
    Ok(candidates.contains(&ip).then_some(ip))
}

/// The IPv4 addresses in 100.64.0.0/10 on `utun` interfaces.
pub(super) fn utun_cgnat_ips() -> Vec<Ipv4Addr> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list`, which is only read here and freed once, after the last read.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut p = list;
        while let Some(ifa) = p.as_ref() {
            p = ifa.ifa_next;
            if ifa.ifa_addr.is_null()
                || i32::from((*ifa.ifa_addr).sa_family) != libc::AF_INET
                || !std::ffi::CStr::from_ptr(ifa.ifa_name)
                    .to_bytes()
                    .starts_with(b"utun")
            {
                continue;
            }
            let ip = Ipv4Addr::from(u32::from_be(
                (*(ifa.ifa_addr as *const libc::sockaddr_in))
                    .sin_addr
                    .s_addr,
            ));
            let [a, b, ..] = ip.octets();
            if a == 100 && b & 0xc0 == 64 {
                found.push(ip);
            }
        }
        libc::freeifaddrs(list);
        found
    }
}
