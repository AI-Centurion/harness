//! The refresh key: registered at sign-in, it signs every token refresh (PROTOCOL.md 3.2 and 7.5).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::SecretKey;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use serde::{Deserialize, Serialize};

use super::random::random_bytes;

/// The start of a P-256 public key in the "SubjectPublicKeyInfo" DER form, before the 64 bytes of x and y.
const PUBLIC_KEY_INFO_START: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04,
];

/// A P-256 private key as a JSON Web Key, as it is saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JsonWebKey {
    pub kty: String,
    pub crv: String,
    pub d: String,
    pub x: String,
    pub y: String,
}

pub struct RefreshKey(SecretKey);

impl RefreshKey {
    pub fn generate() -> RefreshKey {
        loop {
            if let Ok(key) = SecretKey::from_slice(&random_bytes::<32>()) {
                return RefreshKey(key);
            }
        }
    }

    pub fn from_private_bytes(bytes: &[u8]) -> Result<RefreshKey, String> {
        SecretKey::from_slice(bytes)
            .map(RefreshKey)
            .map_err(|_| "not a P-256 private key".to_string())
    }

    pub fn from_json_web_key(key: &JsonWebKey) -> Result<RefreshKey, String> {
        Self::from_private_bytes(&URL_SAFE_NO_PAD.decode(&key.d).map_err(|e| e.to_string())?)
    }

    pub fn to_json_web_key(&self) -> JsonWebKey {
        let point = self.x_and_y();
        JsonWebKey {
            kty: "EC".into(),
            crv: "P-256".into(),
            d: URL_SAFE_NO_PAD.encode(self.0.to_bytes()),
            x: URL_SAFE_NO_PAD.encode(&point[..32]),
            y: URL_SAFE_NO_PAD.encode(&point[32..]),
        }
    }

    /// The public half in the "SubjectPublicKeyInfo" DER form, 91 bytes.
    pub fn public_key_info(&self) -> Vec<u8> {
        [&PUBLIC_KEY_INFO_START[..], &self.x_and_y()].concat()
    }

    /// An ECDSA P-256 SHA-256 signature of `text`, in ASN.1 DER.
    pub fn sign(&self, text: &str) -> Vec<u8> {
        let signature: Signature = SigningKey::from(&self.0).sign(text.as_bytes());
        signature.to_der().as_bytes().to_vec()
    }

    fn x_and_y(&self) -> Vec<u8> {
        self.0.public_key().to_encoded_point(false).as_bytes()[1..].to_vec()
    }
}
