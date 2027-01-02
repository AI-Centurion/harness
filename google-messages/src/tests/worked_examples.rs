//! The worked examples of PROTOCOL.md section 15.

use p256::SecretKey;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use sha2::{Digest, Sha256};

use super::{hex, to_hex};
use crate::client::requests::{device_address, request_header};
use crate::crypto::file_pieces::{decrypt_file, encrypt_file_with};
use crate::crypto::pairing_keys::{agree, java_hash, request_keys};
use crate::crypto::refresh_key::JsonWebKey;
use crate::crypto::{RefreshKey, RequestKeys, payload};
use crate::emoji::pairing_emoji;
use crate::live::acknowledgements::acknowledgement;
use crate::session::DeviceAddress;
use crate::sign_in::sign_in_gaia::device_name;
use crate::sign_in::ukey2;
use crate::transport::headers::authorization;

const CLIENT_PRIVATE: &str = "0a0c55a327d3fde0be001fe0620ef5717a25454aa33579dc0e4578bd8004c875";
const CLIENT_RANDOM: &str = "101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f";
const CLOSING: &str = "0804124c0a4a080112460a2100c1a8bcdb5749a978c2b1a60cfe36ed6be35dc0ba2d4a8d82d95a62c9d38bde41122100ce5d1a8a2ddc7f09e65b9b40b5f224167c898fc7e69b18e5c5edd5628f3af742";
const OPENING: &str = "080212830108011220101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f1a440864124028ccead7069bbd78755a72facec623a0de91f230512bbaeb5d1ea6c6c5fc00f2fe27c3bd04c5a4c6ac94b5099ebd309049fb992b2f62f1fb4ddc16d76a04dae922174145535f3235365f4342432d484d41435f534841323536";
const PHONE_MESSAGE: &str = "0803127208011220303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f1864224a080112460a210039dcf20711d5e22228a86cc1ae20590483f82a827e304451e5ce3e9f6969eba61221004a129e92e3f821b26baf52948070f1927871ecb5cdc5fcf089ad2b3bc1805173";
const NEXT_STEP: &str = "9ea9e7e157555a1e2f8cafe1c61450f8124395958cbba4632bedea817a1fb623";
const CLIENT_PART: &str = "791df632103b19477c855d055db9114b6a77bc2a8abbbf93caf84fabd75fbff8";
const SERVER_PART: &str = "07e28dd56bb2aa57ede5f84faa07a68b8db37ff133dd9582de0cb65763f893f7";
const AES_KEY_1: &str = "70b7f011f907b55b6fb3b8a4fb36e1fe399d18220d1f554790567519e23cec4c";
const HMAC_KEY_1: &str = "a44fae4d95c505086f34e52ab9ba203f09d404c583e53b2f2b23349a134ffbf0";

fn key32(text: &str) -> [u8; 32] {
    hex(text).try_into().expect("32 bytes")
}

fn example_handshake() -> ukey2::Handshake {
    ukey2::start(
        SecretKey::from_slice(&hex(CLIENT_PRIVATE)).unwrap(),
        key32(CLIENT_RANDOM),
    )
}

#[test]
fn example_1_builds_the_closing_and_the_opening() {
    let handshake = example_handshake();
    assert_eq!(to_hex(&handshake.closing), CLOSING);
    assert_eq!(
        to_hex(&sha2::Sha512::digest(&handshake.closing)),
        "28ccead7069bbd78755a72facec623a0de91f230512bbaeb5d1ea6c6c5fc00f2fe27c3bd04c5a4c6ac94b5099ebd309049fb992b2f62f1fb4ddc16d76a04dae9"
    );
    assert_eq!(to_hex(&handshake.opening), OPENING);
}

#[test]
fn example_1_reads_the_phone_key_and_agrees_on_the_emoji() {
    let handshake = example_handshake();
    let phone_key = ukey2::phone_public_key(&hex(PHONE_MESSAGE)).unwrap();
    let point = phone_key.to_encoded_point(false);
    assert_eq!(
        to_hex(point.x().unwrap()),
        "39dcf20711d5e22228a86cc1ae20590483f82a827e304451e5ce3e9f6969eba6"
    );
    assert_eq!(
        to_hex(point.y().unwrap()),
        "4a129e92e3f821b26baf52948070f1927871ecb5cdc5fcf089ad2b3bc1805173"
    );
    let agreed = agree(
        &handshake.pairing_key,
        &phone_key,
        &handshake.opening,
        &hex(PHONE_MESSAGE),
    );
    assert_eq!(
        to_hex(&agreed.authentication),
        "96db1db367562d59db9f8d4dfbce5bd95cdc9b82b9681f38250b35d1ae23281a"
    );
    assert_eq!(to_hex(&agreed.next_step), NEXT_STEP);
    assert_eq!(pairing_emoji(&agreed.authentication, 0).unwrap(), "🧦");
    assert_eq!(pairing_emoji(&agreed.authentication, 1).unwrap(), "🧀");
    assert!(pairing_emoji(&agreed.authentication, 2).is_err());
}

#[test]
fn a_phone_message_of_another_kind_is_refused() {
    let mut wrong_kind = hex(PHONE_MESSAGE);
    wrong_kind[1] = 0x02;
    assert!(ukey2::phone_public_key(&wrong_kind).is_err());
    assert!(ukey2::phone_public_key(&hex(OPENING)).is_err());
    assert!(ukey2::phone_public_key(b"not protobuf").is_err());
}

#[test]
fn example_2_derives_the_request_keys_of_both_versions() {
    assert_eq!(java_hash(&hex(CLIENT_PART)), 499_328_236);
    assert_eq!(java_hash(&hex(SERVER_PART)), 136_986_400);
    let version_0 = request_keys(&key32(NEXT_STEP), 0).unwrap();
    assert_eq!(
        (to_hex(&version_0.aes), to_hex(&version_0.hmac)),
        (CLIENT_PART.to_string(), SERVER_PART.to_string())
    );
    let version_1 = request_keys(&key32(NEXT_STEP), 1).unwrap();
    assert_eq!(
        (to_hex(&version_1.aes), to_hex(&version_1.hmac)),
        (AES_KEY_1.to_string(), HMAC_KEY_1.to_string())
    );
    assert!(request_keys(&key32(NEXT_STEP), 2).is_err());
}

#[test]
fn example_3_encrypts_and_decrypts_a_request() {
    let keys = RequestKeys {
        aes: key32(AES_KEY_1),
        hmac: key32(HMAC_KEY_1),
    };
    let body = hex("120235371a0431303933");
    let counter: [u8; 16] = hex("000102030405060708090a0b0c0d0e0f").try_into().unwrap();
    let whole = payload::encrypt_with_counter(&keys, &body, counter);
    assert_eq!(
        to_hex(&whole),
        "da682ea0e78518699b22000102030405060708090a0b0c0d0e0f97f9416edca930dea347138204395a167416e2b15d71b7b617b80a77e845c571"
    );
    assert_eq!(payload::decrypt(&keys, &whole).unwrap(), body);
    let mut tampered = whole.clone();
    tampered[0] ^= 1;
    assert!(payload::decrypt(&keys, &tampered).is_err());
    assert!(payload::decrypt(&keys, &whole[..47]).is_err());
    assert_eq!(
        payload::decrypt(&keys, &payload::encrypt(&keys, &body)).unwrap(),
        body
    );
}

fn example_4_key() -> JsonWebKey {
    JsonWebKey {
        kty: "EC".into(),
        crv: "P-256".into(),
        d: "WZJ_l3ku8KDKV3PkHNYskPDTUXxc-jD4hzYsl9A3aaU".into(),
        x: "e0yGxVukQrCz3p7TVdC0L09vb7WYtaOmzxMtdKHqKIk".into(),
        y: "w5sx5qsrwhw17ryxsaAtyvw7vrCrBEDrFkSdizF6kGE".into(),
    }
}

#[test]
fn example_4_signs_a_token_refresh() {
    let key = RefreshKey::from_private_bytes(&hex(
        "59927f97792ef0a0ca5773e41cd62c90f0d3517c5cfa30f887362c97d03769a5",
    ))
    .unwrap();
    assert_eq!(key.to_json_web_key(), example_4_key());
    let public_key_info = key.public_key_info();
    assert_eq!(
        to_hex(&public_key_info),
        "3059301306072a8648ce3d020106082a8648ce3d030107034200047b4c86c55ba442b0b3de9ed355d0b42f4f6f6fb598b5a3a6cf132d74a1ea2889c39b31e6ab2bc21c35eebcb1b1a02dcafc3bbeb0ab0440eb16449d8b317a9061"
    );
    let verifying = VerifyingKey::from_sec1_bytes(&public_key_info[26..]).unwrap();
    let text = "3f1e8a52-6c0d-4b7e-9a14-2d5c8e7f0b61:1767268800123000";
    let given = Signature::from_der(&hex("3046022100e4ddaea547f63a596282e74d5786c5517512e18ccd43198a7560aea7a71bd8c5022100bb98b53a7c96aba03c77c8a64d29e0042f435bc4022832284212c8620ea00c76")).unwrap();
    assert!(verifying.verify(text.as_bytes(), &given).is_ok());
    let own = Signature::from_der(&key.sign(text)).unwrap();
    assert!(verifying.verify(text.as_bytes(), &own).is_ok());
    let reloaded = RefreshKey::from_json_web_key(&example_4_key()).unwrap();
    assert_eq!(reloaded.public_key_info(), public_key_info);
}

#[test]
fn example_5_encrypts_a_file_in_small_pieces() {
    let key = key32("404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f");
    let file = b"Made-up file for Harness tests: three pieces of thirty-six bytes at most, done.";
    let encrypted = encrypt_file_with(&key, file, 6, |piece| [0xa0 + piece as u8; 12]);
    let expected = [
        "0006",
        "a0a0a0a0a0a0a0a0a0a0a0a0",
        "5ddceb6c622275f8aea33b82024cb0636567474f85d5111f61e312fd1cb0863753ff37e8",
        "1dc76bdf1145387da6a00513b2268dd2",
        "a1a1a1a1a1a1a1a1a1a1a1a1",
        "bdda5bfdf652fa9eac6ac6540f2527a6f96d072c6b09820fbc196639836d6df6ded3a2a6",
        "18fdee5e671ee21bea3f6eb91ac019a3",
        "a2a2a2a2a2a2a2a2a2a2a2a2",
        "ce3e567a4c1def",
        "df2cfca04467c05b76052f6cc6849240",
    ]
    .concat();
    assert_eq!(to_hex(&encrypted), expected);
    assert_eq!(decrypt_file(&key, &encrypted).unwrap(), file);
}

#[test]
fn example_5_encrypts_a_file_in_full_size_pieces() {
    let key = key32("404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f");
    let file: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
    assert_eq!(
        to_hex(&Sha256::digest(&file)),
        "9dc177c2fde29dea8e7c29f7ddf147b7c449c99d049c62f3aac0a5933ecf76a3"
    );
    let encrypted = encrypt_file_with(&key, &file, 15, |piece| [0xb0 + piece as u8; 12]);
    assert_eq!(encrypted.len(), 70_086);
    assert_eq!(
        to_hex(&Sha256::digest(&encrypted)),
        "7545e6402a4ce8e81b0e4717cbce94cfacf39dd706d06c177bba589e42809119"
    );
    assert_eq!(decrypt_file(&key, &encrypted).unwrap(), file);
}

#[test]
fn a_file_with_a_piece_moved_or_cut_is_refused() {
    let key = [7u8; 32];
    let file = vec![1u8; 100];
    let encrypted = encrypt_file_with(&key, &file, 6, |piece| [piece as u8; 12]);
    assert!(decrypt_file(&key, &encrypted[..encrypted.len() - 35]).is_err());
    let mut swapped = encrypted[..2].to_vec();
    swapped.extend_from_slice(&encrypted[66..130]);
    swapped.extend_from_slice(&encrypted[2..66]);
    swapped.extend_from_slice(&encrypted[130..]);
    assert!(decrypt_file(&key, &swapped).is_err());
}

#[test]
fn example_6_writes_an_acknowledgement_in_the_json_array_form() {
    let header = request_header("0b6f2d3e-1c4a-4e8b-9f70-5a2c3d4e5f60", vec![1, 2, 3, 4]);
    let browser = device_address(&DeviceAddress {
        user_number: 7,
        source_id: "s1".into(),
        network: "GDitto".into(),
    });
    let written = acknowledgement(header, &["abc".to_string()], &browser)
        .to_json()
        .to_string();
    assert_eq!(
        written,
        r#"[["0b6f2d3e-1c4a-4e8b-9f70-5a2c3d4e5f60",null,"GDitto",null,null,"AQIDBA==",[null,null,2026,9,2,null,4,null,6]],[],null,[["abc",[7,"s1","GDitto"]]]]"#
    );
}

#[test]
fn example_7_makes_the_authorization_header() {
    assert_eq!(
        authorization("ExampleOnlyNotARealValue/AbC-dEf_123", 1_767_268_800),
        "SAPISIDHASH 1767268800_d73111471a6e74127b9f8f70e15d60ba6e3ff2db"
    );
}

#[test]
fn example_8_names_the_device() {
    assert_eq!(
        device_name("6f0b2c4e-8d1a-4f3b-9c7e-a5d2e1f08b34"),
        "messages-web-6f0b2c4e8d1a4f3b9c7ea5d2e1f08b34"
    );
}
