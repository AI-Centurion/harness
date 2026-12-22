//! This Mac's public address, as a STUN server sees its UDP socket (RFC 5389 Binding): the server-reflexive candidate
//! a phone on another network reaches it at.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;

pub(super) const SERVER: &str = "stun.cloudflare.com:3478";
const MAGIC: u32 = 0x2112_A442;
const BINDING_REQUEST: u16 = 0x0001;
const BINDING_SUCCESS: u16 = 0x0101;
const XOR_MAPPED_ADDRESS: u16 = 0x0020;
const TRIES: usize = 3;
const WAIT: Duration = Duration::from_millis(500);

/// The address `server` sees `socket` at; None when it does not answer within about 1.5 seconds.
pub(super) async fn public_address(socket: &UdpSocket, server: &str) -> Option<SocketAddr> {
    let server = tokio::net::lookup_host(server)
        .await
        .ok()?
        .find(SocketAddr::is_ipv4)?;
    let id: [u8; 12] = rand_id();
    let request = binding_request(&id);
    let mut buf = [0u8; 576];
    for _ in 0..TRIES {
        socket.send_to(&request, server).await.ok()?;
        let deadline = tokio::time::Instant::now() + WAIT;
        while let Ok(Ok((n, from))) =
            tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await
        {
            if from == server {
                if let Some(addr) = mapped_address(&buf[..n], &id) {
                    return Some(addr);
                }
            }
        }
    }
    None
}

fn rand_id() -> [u8; 12] {
    let mut id = [0u8; 12];
    id.copy_from_slice(&uuid::Uuid::new_v4().as_bytes()[..12]);
    id
}

pub(super) fn binding_request(id: &[u8; 12]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(&BINDING_REQUEST.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.extend_from_slice(id);
    out
}

/// The XOR-MAPPED-ADDRESS of a Binding success response to the request `id`.
pub(super) fn mapped_address(msg: &[u8], id: &[u8; 12]) -> Option<SocketAddr> {
    let u16_at = |at: usize| {
        msg.get(at..at + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
    };
    if u16_at(0)? != BINDING_SUCCESS
        || msg.get(4..8)? != MAGIC.to_be_bytes()
        || msg.get(8..20)? != id
    {
        return None;
    }
    let end = (20 + u16_at(2)? as usize).min(msg.len());
    let mut at = 20;
    while at + 4 <= end {
        let (kind, len) = (u16_at(at)?, u16_at(at + 2)? as usize);
        let value = msg.get(at + 4..at + 4 + len)?;
        if kind == XOR_MAPPED_ADDRESS {
            return xor_address(value, id);
        }
        at += 4 + len.div_ceil(4) * 4;
    }
    None
}

fn xor_address(value: &[u8], id: &[u8; 12]) -> Option<SocketAddr> {
    let port = u16::from_be_bytes(value.get(2..4)?.try_into().ok()?) ^ (MAGIC >> 16) as u16;
    let key: Vec<u8> = MAGIC.to_be_bytes().iter().chain(id).copied().collect();
    let ip = match value.get(1)? {
        1 => {
            let b: [u8; 4] = value.get(4..8)?.try_into().ok()?;
            IpAddr::V4(Ipv4Addr::from(std::array::from_fn::<u8, 4, _>(|i| {
                b[i] ^ key[i]
            })))
        }
        2 => {
            let b: [u8; 16] = value.get(4..20)?.try_into().ok()?;
            IpAddr::V6(Ipv6Addr::from(std::array::from_fn::<u8, 16, _>(|i| {
                b[i] ^ key[i]
            })))
        }
        _ => return None,
    };
    Some(SocketAddr::new(ip, port))
}
