//! The random values a PKCE sign-in needs: the verifier Harness keeps, the challenge the service is shown, and the
//! state that ties the service's answer to this sign-in.

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};

/// 32 random bytes as URL-safe Base64: 43 characters, inside the 43 to 128 that PKCE allows for a verifier.
pub fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    openssl::rand::rand_bytes(&mut bytes).map_err(|e| e.to_string())?;
    encode(&bytes)
}

/// The S256 challenge for `verifier`: its SHA-256 as URL-safe Base64 without padding.
pub fn challenge(verifier: &str) -> Result<String, String> {
    encode(&openssl::sha::sha256(verifier.as_bytes()))
}

fn encode(bytes: &[u8]) -> Result<String, String> {
    Base64UrlSafeNoPadding::encode_to_string(bytes).map_err(|e| e.to_string())
}
