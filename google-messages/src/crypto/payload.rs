//! Encrypting requests to the phone and decrypting its replies: AES-256-CTR, then HMAC-SHA256 (PROTOCOL.md 7.7).

use ctr::cipher::{KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::pairing_keys::RequestKeys;
use super::random::random_bytes;

type Aes256Ctr = ctr::Ctr128BE<aes::Aes256>;

pub fn encrypt(keys: &RequestKeys, payload: &[u8]) -> Vec<u8> {
    encrypt_with_counter(keys, payload, random_bytes())
}

/// With a chosen counter block, for the worked example.
pub fn encrypt_with_counter(keys: &RequestKeys, payload: &[u8], counter: [u8; 16]) -> Vec<u8> {
    let mut out = payload.to_vec();
    Aes256Ctr::new_from_slices(&keys.aes, &counter)
        .expect("32-byte key, 16-byte counter")
        .apply_keystream(&mut out);
    out.extend_from_slice(&counter);
    let tag = mac(keys, &out).finalize().into_bytes();
    out.extend_from_slice(&tag);
    out
}

pub fn decrypt(keys: &RequestKeys, data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 48 {
        return Err("encrypted data too short".into());
    }
    let (signed, tag) = data.split_at(data.len() - 32);
    mac(keys, signed)
        .verify_slice(tag)
        .map_err(|_| "encrypted data failed its check")?;
    let (ciphertext, counter) = signed.split_at(signed.len() - 16);
    let mut out = ciphertext.to_vec();
    Aes256Ctr::new_from_slices(&keys.aes, counter)
        .expect("32-byte key, 16-byte counter")
        .apply_keystream(&mut out);
    Ok(out)
}

fn mac(keys: &RequestKeys, data: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(&keys.hmac).expect("HMAC takes any key length");
    mac.update(data);
    mac
}
