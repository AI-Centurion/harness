//! Noise_IK_25519_AESGCM_SHA256, with this Mac as the responder. AES-GCM and SHA-256 because the browser's WebCrypto
//! has them. The browser knows this Mac's static key from the pairing or invite link, so its first message is already
//! encrypted to this Mac and proves the browser's own static key.
//!
//! After the handshake each frame carries its nonce in the clear (8 bytes, big-endian) before the ciphertext, so
//! frames may arrive out of order: they can come over the relay and over the data channel at once. `Window` refuses
//! a nonce seen before, or older than the window.

use snow::{Builder, HandshakeState, StatelessTransportState};

pub(in crate::remote) const PARAMS: &str = "Noise_IK_25519_AESGCM_SHA256";
/// The most a Noise message holds, the 16-byte tag included.
pub(in crate::remote) const NOISE_MAX: usize = 65535;
const NONCE: usize = 8;

/// This Mac's side of a handshake, from the browser's first message.
pub(in crate::remote) struct Responder {
    state: HandshakeState,
}

impl Responder {
    /// Reads the browser's first message. Gives the payload it carried and the browser's static public key.
    pub(in crate::remote) fn read(
        private: &[u8],
        first: &[u8],
    ) -> Result<(Self, Vec<u8>, Vec<u8>), String> {
        let params = PARAMS.parse().map_err(|e: snow::Error| e.to_string())?;
        let mut state = Builder::new(params)
            .local_private_key(private)
            .and_then(|b| b.build_responder())
            .map_err(|e| e.to_string())?;
        let mut payload = vec![0u8; NOISE_MAX];
        let n = state
            .read_message(first, &mut payload)
            .map_err(|e| e.to_string())?;
        payload.truncate(n);
        let key = state
            .get_remote_static()
            .ok_or("The handshake named no key.")?
            .to_vec();
        Ok((Responder { state }, payload, key))
    }

    /// The answer, carrying `payload`, and the cipher for what follows.
    pub(in crate::remote) fn answer(mut self, payload: &[u8]) -> Result<(Vec<u8>, Cipher), String> {
        let mut out = vec![0u8; NOISE_MAX];
        let n = self
            .state
            .write_message(payload, &mut out)
            .map_err(|e| e.to_string())?;
        out.truncate(n);
        let state = self
            .state
            .into_stateless_transport_mode()
            .map_err(|e| e.to_string())?;
        Ok((
            out,
            Cipher {
                state,
                next: 0,
                window: Window::default(),
            },
        ))
    }
}

/// Encrypts and decrypts frames after the handshake.
pub(in crate::remote) struct Cipher {
    state: StatelessTransportState,
    next: u64,
    window: Window,
}

impl Cipher {
    pub(in crate::remote) fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let nonce = self.next;
        self.next += 1;
        let mut out = vec![0u8; NONCE + plain.len() + 16];
        out[..NONCE].copy_from_slice(&nonce.to_be_bytes());
        let n = self
            .state
            .write_message(nonce, plain, &mut out[NONCE..])
            .map_err(|e| e.to_string())?;
        out.truncate(NONCE + n);
        Ok(out)
    }

    /// None for a frame that does not decrypt, or was seen before.
    pub(in crate::remote) fn open(&mut self, frame: &[u8]) -> Option<Vec<u8>> {
        let nonce = u64::from_be_bytes(frame.get(..NONCE)?.try_into().ok()?);
        if !self.window.fresh(nonce) {
            return None;
        }
        let mut out = vec![0u8; frame.len()];
        let n = self
            .state
            .read_message(nonce, &frame[NONCE..], &mut out)
            .ok()?;
        self.window.mark(nonce);
        out.truncate(n);
        Some(out)
    }
}

/// The nonces seen among the last `Window::SIZE`.
#[derive(Default)]
pub(in crate::remote) struct Window {
    /// One more than the highest nonce seen.
    top: u64,
    /// Bit i of word i / 64: nonce top - 1 - i was seen.
    seen: [u64; 16],
}

impl Window {
    const SIZE: u64 = 1024;

    pub(in crate::remote) fn fresh(&self, nonce: u64) -> bool {
        if nonce >= self.top {
            return true;
        }
        let back = self.top - 1 - nonce;
        back < Self::SIZE && self.seen[(back / 64) as usize] & (1 << (back % 64)) == 0
    }

    pub(in crate::remote) fn mark(&mut self, nonce: u64) {
        if nonce >= self.top {
            let shift = nonce + 1 - self.top;
            self.shift(shift);
            self.top = nonce + 1;
        }
        let back = self.top - 1 - nonce;
        self.seen[(back / 64) as usize] |= 1 << (back % 64);
    }

    /// Moves every bit `by` places back.
    fn shift(&mut self, by: u64) {
        if by >= Self::SIZE {
            self.seen = [0; 16];
            return;
        }
        let (words, bits) = ((by / 64) as usize, by % 64);
        for i in (0..16usize).rev() {
            let low = i.checked_sub(words).map_or(0, |j| self.seen[j]);
            let lower = i.checked_sub(words + 1).map_or(0, |j| self.seen[j]);
            self.seen[i] = if bits == 0 {
                low
            } else {
                (low << bits) | (lower >> (64 - bits))
            };
        }
    }
}
