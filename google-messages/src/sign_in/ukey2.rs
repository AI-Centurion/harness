//! The UKEY2 handshake messages of the pairing, with P-256 keys and SHA-512 commitments (PROTOCOL.md 3.5 and 3.6).

use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use sha2::{Digest, Sha512};

use crate::wire::{Fields, Message};

const OPENING: i64 = 2;
const PHONE_OPENING: i64 = 3;
const CLOSING: i64 = 4;
const P256: i64 = 1;
const P256_SHA512: i64 = 100;

/// Our side of the handshake, made before the first message as the opening commits to the closing.
pub struct Handshake {
    pub pairing_key: SecretKey,
    /// The opening message as sent.
    pub opening: Vec<u8>,
    /// The closing message, sent after the emoji is shown.
    pub closing: Vec<u8>,
}

pub fn start(pairing_key: SecretKey, random: [u8; 32]) -> Handshake {
    let closing_body =
        Message::new(1).message(1, public_key_description(&pairing_key.public_key()));
    let closing = Message::new(2)
        .int(1, CLOSING)
        .bytes(2, closing_body.to_binary())
        .to_binary();
    let commitment = Message::new(2)
        .int(1, P256_SHA512)
        .bytes(2, Sha512::digest(&closing).to_vec());
    let opening_body = Message::new(4)
        .int(1, 1)
        .bytes(2, random.to_vec())
        .message(3, commitment)
        .text(4, "AES_256_CBC-HMAC_SHA256");
    let opening = Message::new(2)
        .int(1, OPENING)
        .bytes(2, opening_body.to_binary())
        .to_binary();
    Handshake {
        pairing_key,
        opening,
        closing,
    }
}

/// {1 = 1 (P-256), 2 {1 x, 2 y}}, each coordinate 32 bytes with a zero byte in front.
fn public_key_description(key: &PublicKey) -> Message {
    let point = key.to_encoded_point(false);
    let coordinate = |c: &[u8]| [&[0u8][..], c].concat();
    let x = coordinate(point.x().expect("an uncompressed point has x"));
    let y = coordinate(point.y().expect("an uncompressed point has y"));
    Message::new(2)
        .int(1, P256)
        .message(2, Message::new(2).bytes(1, x).bytes(2, y))
}

/// The phone's public key from its UKEY2 message. Anything else than a well-formed phone opening is refused.
pub fn phone_public_key(phone_message: &[u8]) -> Result<PublicKey, String> {
    let refused = || "The phone's answer to the pairing was not understood.".to_string();
    let message = Fields::parse(phone_message).map_err(|_| refused())?;
    if message.int(1) != PHONE_OPENING {
        return Err(refused());
    }
    let body = message.message(2);
    if body.int(1) != 1 || body.bytes(2).len() != 32 || body.int(3) != P256_SHA512 {
        return Err(refused());
    }
    let key = body.message(4).message(2);
    let (x, y) = (
        coordinate(&key.bytes(1)).ok_or_else(refused)?,
        coordinate(&key.bytes(2)).ok_or_else(refused)?,
    );
    PublicKey::from_sec1_bytes(&[&[4u8][..], &x, &y].concat()).map_err(|_| refused())
}

/// A coordinate of 32 bytes, or 33 with a leading zero; shorter ones are padded.
fn coordinate(bytes: &[u8]) -> Option<[u8; 32]> {
    let bytes = match bytes {
        [0, rest @ ..] if bytes.len() == 33 => rest,
        _ if bytes.len() <= 32 => bytes,
        _ => return None,
    };
    let mut out = [0u8; 32];
    out[32 - bytes.len()..].copy_from_slice(bytes);
    Some(out)
}
