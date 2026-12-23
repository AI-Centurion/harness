//! The key a run's runner proves it is by. It is made from a secret this Mac set on the GitHub repository and the run's
//! public id, so each run has its own and nothing secret goes into the run's inputs or log. The runner program makes
//! the same key (runner/key.mjs).

use openssl::hash::MessageDigest;
use openssl::pkey::{Id, PKey};
use openssl::sign::Signer;

use super::*;

const SECRET_SETTING: &str = "runner_secret";

/// This Mac's secret for runners, made and saved the first time.
pub(crate) fn run_secret(c: &Connection) -> Result<Vec<u8>, String> {
    if let Some(saved) = db::get_setting(c, SECRET_SETTING)? {
        return from_b64url(&saved);
    }
    let secret = random_bytes::<32>()?;
    db::set_setting(c, SECRET_SETTING, &b64url(&secret))?;
    Ok(secret.to_vec())
}

/// The X25519 private key of run `id`: HMAC-SHA256 of the secret, over the id.
pub(super) fn run_private_key(secret: &[u8], id: &str) -> Result<Vec<u8>, String> {
    let hmac = PKey::hmac(secret).map_err(|e| e.to_string())?;
    let mut signer = Signer::new(MessageDigest::sha256(), &hmac).map_err(|e| e.to_string())?;
    signer.sign_oneshot_to_vec(format!("harness-runner:{id}").as_bytes()).map_err(|e| e.to_string())
}

pub(super) fn run_public_key(secret: &[u8], id: &str) -> Result<Vec<u8>, String> {
    let private = PKey::private_key_from_raw_bytes(&run_private_key(secret, id)?, Id::X25519).map_err(|e| e.to_string())?;
    private.raw_public_key().map_err(|e| e.to_string())
}
