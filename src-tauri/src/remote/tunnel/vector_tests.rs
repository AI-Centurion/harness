//! The handshake and a frame with fixed keys, which relay/loader/noise.test.js makes the same from the browser's side:
//! the two implementations stay the same protocol.

use openssl::pkey::{Id, PKey};
use serde_json::{json, Value};
use snow::Builder;

use super::*;

const VECTOR: &str = include_str!("../../../../relay/test/noise-vector.json");

fn public(private: &[u8; 32]) -> Vec<u8> {
    PKey::private_key_from_raw_bytes(private, Id::X25519)
        .unwrap()
        .raw_public_key()
        .unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Device static [1; 32], device ephemeral [2; 32], Mac static [3; 32], Mac ephemeral [4; 32].
fn vector() -> Value {
    let params = || PARAMS.parse().unwrap();
    let mut init = Builder::new(params())
        .local_private_key(&[1; 32])
        .unwrap()
        .remote_public_key(&public(&[3; 32]))
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&[2; 32])
        .build_initiator()
        .unwrap();
    let mut buf = vec![0u8; NOISE_MAX];
    let n = init
        .write_message(br#"{"name":"Pixel"}"#, &mut buf)
        .unwrap();
    let first = buf[..n].to_vec();

    let (responder, payload, key) = Responder::read(&[3; 32], &first).unwrap();
    assert_eq!(payload, br#"{"name":"Pixel"}"#);
    assert_eq!(key, public(&[1; 32]));
    drop(responder);

    let mut mac = Builder::new(params())
        .local_private_key(&[3; 32])
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&[4; 32])
        .build_responder()
        .unwrap();
    mac.read_message(&first, &mut buf).unwrap();
    let n = mac
        .write_message(br#"{"access":"full"}"#, &mut buf)
        .unwrap();
    let second = buf[..n].to_vec();
    let mac = mac.into_stateless_transport_mode().unwrap();
    let n = mac.write_message(0, b"ping", &mut buf).unwrap();
    let frame = [&0u64.to_be_bytes()[..], &buf[..n]].concat();

    json!({
        "device": hex(&public(&[1; 32])),
        "mac": hex(&public(&[3; 32])),
        "first": hex(&first),
        "second": hex(&second),
        "frame": hex(&frame),
    })
}

#[test]
fn the_browsers_handshake_matches_snows() {
    let expected: Value = serde_json::from_str(VECTOR).unwrap();
    assert_eq!(
        vector(),
        expected,
        "\n{}",
        serde_json::to_string_pretty(&vector()).unwrap()
    );
}
