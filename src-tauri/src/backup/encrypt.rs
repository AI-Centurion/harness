//! The encrypted copy: the whole database, encrypted with AES-256-GCM under a key that Argon2id derives from the backup
//! key, through the OpenSSL the app already builds in. The file starts with a header holding everything but the backup
//! key, so the backup key alone decrypts it on any machine:
//!
//! | bytes | what                                                      |
//! |-------|-----------------------------------------------------------|
//! | 16    | `MAGIC`                                                    |
//! | 4     | Argon2id iterations, big-endian                            |
//! | 4     | Argon2id lanes, big-endian                                 |
//! | 4     | Argon2id memory in KiB, big-endian                         |
//! | 16    | Argon2id salt                                              |
//! | 12    | AES-256-GCM nonce                                          |
//! | …     | the encrypted database, the header as associated data      |
//! | 16    | the GCM tag                                                |

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use openssl::symm::{Cipher, Crypter, Mode};

pub(super) const MAGIC: &[u8; 16] = b"HARNESS-BACKUP-1";
#[cfg(test)]
pub(super) const HEADER_LEN: usize = 16 + 4 * 3 + SALT_LEN + NONCE_LEN;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
pub(super) const TAG_LEN: usize = 16;
/// Argon2id's cost: OWASP's minimum of 3 passes over 64 MiB, on one lane.
const ITERATIONS: u32 = 3;
const LANES: u32 = 1;
const MEMORY_KIB: u32 = 64 * 1024;

/// A new backup key: 32 random bytes as URL-safe base64, one line of text to keep in a password manager.
pub(super) fn new_key() -> Result<String, String> {
    use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
    let mut bytes = [0u8; 32];
    openssl::rand::rand_bytes(&mut bytes).map_err(|e| e.to_string())?;
    Base64UrlSafeNoPadding::encode_to_string(bytes).map_err(|e| e.to_string())
}

/// The AES key Argon2id derives from `passphrase` with `salt` and the cost the header gives.
pub(super) fn derive(
    passphrase: &str,
    salt: &[u8],
    iterations: u32,
    lanes: u32,
    memory_kib: u32,
) -> Result<[u8; 32], String> {
    let mut key = [0u8; 32];
    openssl::kdf::argon2id(
        None,
        passphrase.as_bytes(),
        salt,
        None,
        None,
        iterations,
        lanes,
        memory_kib,
        &mut key,
    )
    .map_err(|e| format!("Could not derive the encryption key: {e}"))?;
    Ok(key)
}

/// Writes `from`, encrypted with `passphrase`, to `to`.
pub(super) fn encrypt_file(from: &Path, to: &Path, passphrase: &str) -> Result<(), String> {
    let err = |e: std::io::Error| format!("Could not write the encrypted copy: {e}");
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    openssl::rand::rand_bytes(&mut salt)
        .and_then(|_| openssl::rand::rand_bytes(&mut nonce))
        .map_err(|e| e.to_string())?;
    let key = derive(passphrase, &salt, ITERATIONS, LANES, MEMORY_KIB)?;
    let mut header = MAGIC.to_vec();
    for n in [ITERATIONS, LANES, MEMORY_KIB] {
        header.extend(n.to_be_bytes());
    }
    header.extend(salt);
    header.extend(nonce);
    let ssl = |e: openssl::error::ErrorStack| format!("Could not encrypt the database: {e}");
    let mut crypter =
        Crypter::new(Cipher::aes_256_gcm(), Mode::Encrypt, &key, Some(&nonce)).map_err(ssl)?;
    crypter.aad_update(&header).map_err(ssl)?;
    let mut input = BufReader::new(File::open(from).map_err(err)?);
    let mut output = BufWriter::new(File::create(to).map_err(err)?);
    output.write_all(&header).map_err(err)?;
    let mut chunk = vec![0u8; 1 << 20];
    let mut sealed = vec![0u8; chunk.len() + 16];
    loop {
        let n = input.read(&mut chunk).map_err(err)?;
        if n == 0 {
            break;
        }
        let m = crypter.update(&chunk[..n], &mut sealed).map_err(ssl)?;
        output.write_all(&sealed[..m]).map_err(err)?;
    }
    let m = crypter.finalize(&mut sealed).map_err(ssl)?;
    output.write_all(&sealed[..m]).map_err(err)?;
    let mut tag = [0u8; TAG_LEN];
    crypter.get_tag(&mut tag).map_err(ssl)?;
    output.write_all(&tag).map_err(err)?;
    output.flush().map_err(err)
}
