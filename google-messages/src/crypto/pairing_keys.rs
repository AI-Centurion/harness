//! The key agreement of the pairing and the request keys it leads to (PROTOCOL.md 7.2 and 7.3).

use hkdf::Hkdf;
use p256::{PublicKey, SecretKey};
use sha2::{Digest, Sha256};

/// A fixed salt of the protocol, for the request keys.
const REQUEST_KEYS_SALT: [u8; 32] = [
    0x82, 0xaa, 0x55, 0xa0, 0xd3, 0x97, 0xf8, 0x83, 0x46, 0xca, 0x1c, 0xee, 0x8d, 0x39, 0x09, 0xb9,
    0x5f, 0x13, 0xfa, 0x7d, 0xeb, 0x1d, 0x4a, 0xb3, 0x83, 0x76, 0xb8, 0x25, 0x6d, 0xa8, 0x55, 0x10,
];

/// What both sides work out from the key agreement.
pub struct AgreedValues {
    /// Chooses the emoji.
    pub authentication: [u8; 32],
    /// Leads to the request keys.
    pub next_step: [u8; 32],
}

/// The keys that encrypt and authenticate every request to the phone and its replies.
#[derive(Clone, Debug, PartialEq)]
pub struct RequestKeys {
    pub aes: [u8; 32],
    pub hmac: [u8; 32],
}

/// `opening` is our opening message as sent; `phone_message` the phone's UKEY2 message exactly as received.
pub fn agree(
    own_key: &SecretKey,
    phone_key: &PublicKey,
    opening: &[u8],
    phone_message: &[u8],
) -> AgreedValues {
    let raw = p256::ecdh::diffie_hellman(own_key.to_nonzero_scalar(), phone_key.as_affine());
    let shared: [u8; 32] = Sha256::digest(raw.raw_secret_bytes()).into();
    let context = [opening, phone_message].concat();
    AgreedValues {
        authentication: derive(&shared, b"UKEY2 v1 auth", &context),
        next_step: derive(&shared, b"UKEY2 v1 next", &context),
    }
}

/// `version` is the key derivation version the phone chose in its first answer.
pub fn request_keys(next_step: &[u8; 32], version: i64) -> Result<RequestKeys, String> {
    let client = derive(next_step, &REQUEST_KEYS_SALT, b"client");
    let server = derive(next_step, &REQUEST_KEYS_SALT, b"server");
    match version {
        0 => Ok(RequestKeys {
            aes: client,
            hmac: server,
        }),
        1 => {
            let (first, second) = if java_hash(&client) < java_hash(&server) {
                (client, server)
            } else {
                (server, client)
            };
            let mixed: [u8; 32] =
                Sha256::digest([&REQUEST_KEYS_SALT[..], &first, &second].concat()).into();
            Ok(RequestKeys {
                aes: derive(&mixed, b"Ditto salt 1", b"Ditto info 1"),
                hmac: derive(&mixed, b"Ditto salt 2", b"Ditto info 2"),
            })
        }
        other => Err(format!(
            "The phone chose key version {other}, which Harness does not know."
        )),
    }
}

/// HKDF with SHA-256, extract and expand, 32 bytes out.
pub fn derive(input_key: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    Hkdf::<Sha256>::new(Some(salt), input_key)
        .expand(info, &mut out)
        .expect("32 bytes is a valid HKDF length");
    out
}

/// Java's hash of a byte array, with bytes read as signed.
pub fn java_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |score, &b| {
        score.wrapping_mul(31).wrapping_add(i32::from(b as i8))
    })
}
