//! A file's encryption: AES-256-GCM in pieces, each bound to its place (PROTOCOL.md 12.3).

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};

use super::random::random_bytes;

/// Senders use pieces of 2^15 bytes.
pub const PIECE_SIZE_POWER: u8 = 15;
const NONCE: usize = 12;
const TAG: usize = 16;

pub fn encrypt_file(key: &[u8; 32], file: &[u8]) -> Vec<u8> {
    encrypt_file_with(key, file, PIECE_SIZE_POWER, |_| random_bytes())
}

/// With a chosen piece size and nonces, for the worked examples.
pub fn encrypt_file_with(
    key: &[u8; 32],
    file: &[u8],
    power: u8,
    nonce_for_piece: impl Fn(u32) -> [u8; NONCE],
) -> Vec<u8> {
    let cipher = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let room = (1usize << power) - NONCE - TAG;
    let mut out = vec![0, power];
    let pieces: Vec<&[u8]> = file.chunks(room).collect();
    for (index, piece) in pieces.iter().enumerate() {
        let nonce = nonce_for_piece(index as u32);
        let associated = associated_data(index as u32, index + 1 == pieces.len());
        let sealed = cipher
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: piece,
                    aad: &associated,
                },
            )
            .expect("AES-GCM encrypts any piece");
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
    }
    out
}

pub fn decrypt_file(key: &[u8], encrypted: &[u8]) -> Result<Vec<u8>, String> {
    let (&[0, power], pieces) = encrypted
        .split_at_checked(2)
        .ok_or("The file is cut off.")?
    else {
        return Err("The file is not in the expected format.".into());
    };
    let size = 1usize
        .checked_shl(u32::from(power))
        .filter(|size| *size > NONCE + TAG && *size <= 1 << 22)
        .ok_or("The file has an impossible piece size.")?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "The file's key is not 32 bytes.")?;
    let count = pieces.chunks(size).count();
    let mut out = Vec::with_capacity(encrypted.len());
    for (index, piece) in pieces.chunks(size).enumerate() {
        if piece.len() < NONCE + TAG {
            return Err("The file is cut off.".into());
        }
        let (nonce, sealed) = piece.split_at(NONCE);
        let associated = associated_data(index as u32, index + 1 == count);
        let nonce = Nonce::try_from(nonce).map_err(|_| "bad nonce")?;
        let opened = cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: sealed,
                    aad: &associated,
                },
            )
            .map_err(|_| "The file failed its check.")?;
        out.extend_from_slice(&opened);
    }
    Ok(out)
}

fn associated_data(index: u32, last: bool) -> [u8; 5] {
    let [a, b, c, d] = index.to_be_bytes();
    [u8::from(last), a, b, c, d]
}
