//! How long to wait before connecting to the relay again: doubling from 1 second to a minute, with jitter so many
//! Macs cut off at once do not all come back at once.

use std::time::Duration;

const FIRST: u64 = 1_000;
const MOST: u64 = 60_000;

#[derive(Default)]
pub(in crate::remote) struct Backoff {
    tries: u32,
}

impl Backoff {
    pub(in crate::remote) fn next(&mut self) -> Duration {
        let base = FIRST.saturating_mul(1 << self.tries.min(16)).min(MOST);
        self.tries += 1;
        let jitter = super::super::random_bytes::<2>()
            .map(|b| u16::from_be_bytes(b) as u64)
            .unwrap_or(0);
        Duration::from_millis(base / 2 + jitter % (base / 2 + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_up_to_a_minute() {
        let mut b = Backoff::default();
        let waits: Vec<u64> = (0..10).map(|_| b.next().as_millis() as u64).collect();
        assert!((500..=1000).contains(&waits[0]));
        assert!((1000..=2000).contains(&waits[1]));
        assert!(waits[9] >= 30_000 && waits[9] <= MOST);
    }
}
