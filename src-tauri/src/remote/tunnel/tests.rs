use serde_json::json;
use snow::Builder;

use super::*;

fn keypair() -> snow::Keypair {
    Builder::new(PARAMS.parse().unwrap())
        .generate_keypair()
        .unwrap()
}

/// A browser's side of the handshake, made with snow, and the Mac's.
fn tunnel(hello: &[u8]) -> (snow::StatelessTransportState, Cipher, Vec<u8>, Vec<u8>) {
    let (mac, browser) = (keypair(), keypair());
    let mut init = Builder::new(PARAMS.parse().unwrap())
        .local_private_key(&browser.private)
        .unwrap()
        .remote_public_key(&mac.public)
        .unwrap()
        .build_initiator()
        .unwrap();
    let mut first = vec![0u8; NOISE_MAX];
    let n = init.write_message(hello, &mut first).unwrap();
    let (responder, payload, key) = Responder::read(&mac.private, &first[..n]).unwrap();
    assert_eq!(key, browser.public);
    let (second, cipher) = responder.answer(b"{\"access\":\"full\"}").unwrap();
    let mut answer = vec![0u8; NOISE_MAX];
    let n = init.read_message(&second, &mut answer).unwrap();
    assert_eq!(&answer[..n], b"{\"access\":\"full\"}");
    (
        init.into_stateless_transport_mode().unwrap(),
        cipher,
        payload,
        key,
    )
}

fn seal(browser: &snow::StatelessTransportState, nonce: u64, plain: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 8 + plain.len() + 16];
    out[..8].copy_from_slice(&nonce.to_be_bytes());
    let n = browser.write_message(nonce, plain, &mut out[8..]).unwrap();
    out.truncate(8 + n);
    out
}

#[test]
fn the_handshake_carries_the_hello_and_proves_the_browsers_key() {
    let (_, _, payload, _) = tunnel(b"{\"name\":\"Pixel\"}");
    assert_eq!(payload, b"{\"name\":\"Pixel\"}");
}

#[test]
fn a_first_message_for_another_mac_is_refused() {
    let (other, browser) = (keypair(), keypair());
    let mut init = Builder::new(PARAMS.parse().unwrap())
        .local_private_key(&browser.private)
        .unwrap()
        .remote_public_key(&other.public)
        .unwrap()
        .build_initiator()
        .unwrap();
    let mut first = vec![0u8; NOISE_MAX];
    let n = init.write_message(b"{}", &mut first).unwrap();
    assert!(Responder::read(&keypair().private, &first[..n]).is_err());
}

#[test]
fn frames_open_in_any_order_but_only_once() {
    let (browser, mut mac, _, _) = tunnel(b"{}");
    let (a, b) = (seal(&browser, 0, b"first"), seal(&browser, 1, b"second"));
    assert_eq!(mac.open(&b).unwrap(), b"second");
    assert_eq!(mac.open(&a).unwrap(), b"first");
    assert_eq!(mac.open(&a), None);
    let mut tampered = seal(&browser, 2, b"third");
    *tampered.last_mut().unwrap() ^= 1;
    assert_eq!(mac.open(&tampered), None);
    assert_eq!(mac.open(&[0, 1]), None);
    // The Mac's frames open on the browser's side, each with its own nonce.
    let sealed = mac.seal(b"answer").unwrap();
    let mut out = vec![0u8; sealed.len()];
    let n = browser
        .read_message(
            u64::from_be_bytes(sealed[..8].try_into().unwrap()),
            &sealed[8..],
            &mut out,
        )
        .unwrap();
    assert_eq!(&out[..n], b"answer");
    assert_eq!(mac.seal(b"next").unwrap()[..8], 1u64.to_be_bytes());
}

#[test]
fn the_window_refuses_nonces_seen_or_too_old() {
    let mut w = Window::default();
    for n in [5, 3, 70, 2000] {
        assert!(w.fresh(n));
        w.mark(n);
        assert!(!w.fresh(n));
    }
    // 70 and 2000 are 1930 apart: 70 has left the window, 1500 has not been seen.
    assert!(!w.fresh(70) && !w.fresh(5));
    assert!(w.fresh(1500) && w.fresh(1999));
    w.mark(2064);
    assert!(!w.fresh(2000) && w.fresh(2001));
}

#[test]
fn a_large_message_is_cut_into_frames_and_put_back_together() {
    let body: Vec<u8> = (0..150_000u32).map(|i| i as u8).collect();
    let msg = Msg::new(json!({ "op": "attach" }), body.clone());
    let parts = frames(7, &msg, true);
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|p| p.len() <= PART + 5));
    let mut a = Assembler::default();
    assert_eq!(a.take(&parts[0]), Ok(Arrived::Part));
    assert_eq!(a.take(&parts[1]), Ok(Arrived::Part));
    assert_eq!(
        a.take(&parts[2]),
        Ok(Arrived::Message {
            stream: 7,
            msg,
            end: true
        })
    );
}

#[test]
fn streams_are_put_back_together_apart() {
    let mut a = Assembler::default();
    let one = frames(1, &Msg::new(json!({ "n": 1 }), vec![1; PART]), false);
    let two = frames(2, &Msg::new(json!({ "n": 2 }), []), false);
    assert_eq!(a.take(&one[0]), Ok(Arrived::Part));
    assert!(matches!(
        a.take(&two[0]),
        Ok(Arrived::Message {
            stream: 2,
            end: false,
            ..
        })
    ));
    assert!(matches!(
        a.take(&one[1]),
        Ok(Arrived::Message {
            stream: 1,
            end: false,
            ..
        })
    ));
    // A bare end closes the stream.
    assert_eq!(a.take(&[0, 0, 0, 1, LAST | END]), Ok(Arrived::End(1)));
}

#[test]
fn a_bad_or_oversized_message_closes_the_tunnel() {
    let mut a = Assembler::default();
    assert!(a.take(&[0, 0]).is_err());
    assert!(a.take(&[0, 0, 0, 1, LAST, 0, 0, 0, 9, b'{']).is_err());
    let big = vec![0u8; PART];
    let mut frame = vec![0, 0, 0, 3, 0];
    frame.extend_from_slice(&big);
    let err = (0..=MAX_MESSAGE / PART)
        .map(|_| a.take(&frame))
        .find(|r| r.is_err());
    assert_eq!(err, Some(Err("A message was too large.")));
}
