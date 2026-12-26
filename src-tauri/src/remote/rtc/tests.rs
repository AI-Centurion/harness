use std::time::Duration;

use str0m::change::SdpAnswer;
use str0m::net::{Protocol, Receive};
use str0m::{Event, Input, Output, Rtc};

use super::driver::sleeps_until;
use super::stun::{binding_request, mapped_address, public_address};
use super::*;

/// RFC 5769 2.2, the sample IPv4 response: XOR-MAPPED-ADDRESS 192.0.2.1:32853, after a SOFTWARE attribute.
const ID: [u8; 12] = [0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae];

fn response(id: &[u8; 12]) -> Vec<u8> {
    let mut r = vec![0x01, 0x01, 0x00, 0x3c, 0x21, 0x12, 0xa4, 0x42];
    r.extend_from_slice(id);
    r.extend_from_slice(&[0x80, 0x22, 0x00, 0x0b]);
    r.extend_from_slice(b"test vector ");
    r.extend_from_slice(&[0x00, 0x20, 0x00, 0x08, 0x00, 0x01, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43]);
    r.extend_from_slice(&[0x00, 0x08, 0x00, 0x14]);
    r.extend_from_slice(&[0x5a; 20]);
    r.extend_from_slice(&[0x80, 0x28, 0x00, 0x04, 0xc0, 0x7d, 0x4c, 0x96]);
    r
}

#[test]
fn reads_the_mapped_address_of_the_rfc_sample() {
    assert_eq!(mapped_address(&response(&ID), &ID), Some("192.0.2.1:32853".parse().unwrap()));
}

#[test]
fn ignores_answers_to_other_requests_and_short_ones() {
    assert_eq!(mapped_address(&response(&ID), &[0; 12]), None);
    let mut error = response(&ID);
    error[1] = 0x11;
    assert_eq!(mapped_address(&error, &ID), None);
    assert_eq!(mapped_address(&response(&ID)[..30], &ID), None);
}

#[test]
fn an_open_link_sleeps_past_the_time_to_connect() {
    let give_up = Instant::now();
    let wake = give_up + Duration::from_secs(1);
    assert_eq!(sleeps_until(wake, give_up, true), wake);
    assert_eq!(sleeps_until(wake, give_up, false), give_up);
}

#[test]
fn a_binding_request_is_a_bare_header() {
    let r = binding_request(&ID);
    assert_eq!(&r[..8], &[0x00, 0x01, 0x00, 0x00, 0x21, 0x12, 0xa4, 0x42]);
    assert_eq!(&r[8..], &ID);
}

#[test]
fn asks_the_server_again_until_it_answers() {
    tauri::async_runtime::block_on(async {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let at = server.local_addr().unwrap().to_string();
        tauri::async_runtime::spawn(async move {
            let mut buf = [0u8; 64];
            let _ignored = server.recv_from(&mut buf).await.unwrap();
            let (_, from) = server.recv_from(&mut buf).await.unwrap();
            let id: [u8; 12] = buf[8..20].try_into().unwrap();
            server.send_to(&response(&id), from).await.unwrap();
        });
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        assert_eq!(public_address(&socket, &at).await, Some("192.0.2.1:32853".parse().unwrap()));
    });
}

#[test]
fn gives_none_when_the_server_never_answers() {
    tauri::async_runtime::block_on(async {
        let silent = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        assert_eq!(public_address(&socket, &silent.local_addr().unwrap().to_string()).await, None);
    });
}

/// A page's end of the channel, as a browser would run it: offers one channel, and drives its peer on `socket`.
struct Page {
    rtc: Rtc,
    socket: UdpSocket,
}

impl Page {
    /// Runs the peer until `want` picks something out of an event, for up to ten seconds.
    async fn until<T>(&mut self, mut want: impl FnMut(Event) -> Option<T>) -> T {
        let local = self.socket.local_addr().unwrap();
        let mut buf = vec![0u8; 2048];
        let give_up = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let wake = match self.rtc.poll_output().unwrap() {
                Output::Timeout(at) => at,
                Output::Transmit(t) => {
                    self.socket.send_to(&t.contents, t.destination).await.unwrap();
                    continue;
                }
                Output::Event(e) => match want(e) {
                    Some(found) => return found,
                    None => continue,
                },
            };
            assert!(tokio::time::Instant::now() < give_up, "the channel did not do what was wanted in time");
            let input = tokio::select! {
                got = self.socket.recv_from(&mut buf) => {
                    let (n, source) = got.unwrap();
                    Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents: buf[..n].try_into().unwrap() })
                }
                _ = tokio::time::sleep_until(wake.into()) => Input::Timeout(Instant::now()),
            };
            self.rtc.handle_input(input).unwrap();
        }
    }
}

#[test]
fn carries_frames_both_ways_once_the_channel_opens() {
    tauri::async_runtime::block_on(async {
        let socket = UdpSocket::bind((interfaces::addresses()[0], 0)).await.unwrap();
        let mut rtc = RtcConfig::new().build(Instant::now());
        rtc.add_local_candidate(Candidate::host(socket.local_addr().unwrap(), "udp").unwrap());
        let mut change = rtc.sdp_api();
        let id = change.add_channel("tunnel".into());
        let (offer, pending) = change.apply().unwrap();

        let (sdp, mut direct) = answer_via(&offer.to_sdp_string(), None).await.unwrap();
        rtc.sdp_api().accept_answer(pending, SdpAnswer::from_sdp_string(&sdp).unwrap()).unwrap();
        let mut page = Page { rtc, socket };
        page.until(|e| matches!(e, Event::ChannelOpen(..)).then_some(())).await;
        assert!(direct.open.await.is_ok());

        page.rtc.channel(id).unwrap().write(true, b"from the page").unwrap();
        let got = tokio::select! {
            got = direct.inbound.recv() => got,
            _ = page.until(|_| None::<()>) => None,
        };
        assert_eq!(got.as_deref(), Some(&b"from the page"[..]));

        let big = vec![7u8; 60_000];
        direct.outbound.send(big.clone()).unwrap();
        let got = page.until(|e| if let Event::ChannelData(d) = e { Some(d.data) } else { None }).await;
        assert_eq!(got, big);
    });
}

#[test]
fn offers_no_loopback_or_link_local_address() {
    let found = interfaces::addresses();
    assert!(!found.is_empty(), "this Mac has a network address");
    assert!(found.iter().all(|ip| !ip.is_loopback() && !ip.to_string().starts_with("169.254.")));
}

#[test]
fn a_runners_offer_keeps_only_its_public_addresses() {
    let candidate = |ip: &str| format!("a=candidate:1 1 UDP 2122317823 {ip} 40000 typ host\r\n");
    let private = ["10.1.0.4", "192.168.1.20", "172.17.0.1", "127.0.0.1", "169.254.169.254", "100.64.0.1", "fe80::1", "a.local"].map(candidate).concat();
    let offer = format!("v=0\r\n{private}{}a=end-of-candidates\r\n", candidate("20.1.2.3"));
    assert_eq!(public_only(&offer), format!("v=0\r\n{}a=end-of-candidates\r\n", candidate("20.1.2.3")));
}
