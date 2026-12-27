//! Keeps a tunnel's frames in order over two paths: the relay, and the direct link to the runner while there is one.
//! Either side may change path at any time; the number each sealed frame starts with (tunnel/noise.rs) puts them back in
//! order. The relay loses no frame while its connection is open; a direct link that drops may, so the frames sent on it
//! are kept until the runner confirms them. The runner's side is github-runner/two-paths.js.

use std::collections::{BTreeMap, VecDeque};

/// More frames than this waiting for an earlier one means that one is not coming.
const MOST_EARLY: usize = 20_000;

fn number(frame: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(frame.get(..8)?.try_into().ok()?))
}

/// The frames that came before one sent earlier.
#[derive(Default)]
pub(super) struct Arriving {
    /// The number of the next frame to read.
    pub(super) next: u64,
    early: BTreeMap<u64, Vec<u8>>,
}

impl Arriving {
    /// The frames that can be read now that `frame` came, in order: none while an earlier one is missing, or when it
    /// came before. None for one without a number, or once an earlier one is not coming.
    pub(super) fn take(&mut self, frame: Vec<u8>) -> Option<Vec<Vec<u8>>> {
        let number = number(&frame)?;
        if number >= self.next {
            self.early.entry(number).or_insert(frame);
        }
        let mut ready = Vec::new();
        while let Some(frame) = self.early.remove(&self.next) {
            ready.push(frame);
            self.next += 1;
        }
        (self.early.len() <= MOST_EARLY).then_some(ready)
    }
}

/// The frames sent on the direct link that may not have arrived.
#[derive(Default)]
pub(super) struct Unconfirmed {
    frames: VecDeque<Vec<u8>>,
}

impl Unconfirmed {
    pub(super) fn add(&mut self, frame: Vec<u8>) {
        self.frames.push_back(frame);
    }

    /// The runner has every frame before number `up_to`.
    pub(super) fn confirmed(&mut self, up_to: u64) {
        while self.frames.front().and_then(|f| number(f)).is_some_and(|n| n < up_to) {
            self.frames.pop_front();
        }
    }

    pub(super) fn take_all(&mut self) -> VecDeque<Vec<u8>> {
        std::mem::take(&mut self.frames)
    }
}
