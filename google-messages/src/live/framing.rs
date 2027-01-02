//! Cuts the live connection's never-ending JSON array into its items (PROTOCOL.md 9.2).

use std::io::Read;

use serde_json::Value;

pub enum Next {
    Item(Value),
    /// The stream ended with `]]`, or the connection closed.
    End,
}

pub struct ItemReader<R: Read> {
    from: R,
    collected: Vec<u8>,
    started: bool,
}

impl<R: Read> ItemReader<R> {
    pub fn new(from: R) -> ItemReader<R> {
        ItemReader {
            from,
            collected: Vec::new(),
            started: false,
        }
    }

    /// The next item. An error is a failed read, such as a minute without data.
    pub fn next(&mut self) -> std::io::Result<Next> {
        loop {
            if let Some(next) = self.take_item() {
                return Ok(next);
            }
            let mut chunk = [0u8; 16 * 1024];
            let read = self.from.read(&mut chunk)?;
            if read == 0 {
                return Ok(Next::End);
            }
            self.collected.extend_from_slice(&chunk[..read]);
        }
    }

    /// An item or the end, when what is collected holds one whole.
    fn take_item(&mut self) -> Option<Next> {
        if !self.started {
            let start = self
                .collected
                .iter()
                .position(|b| !b.is_ascii_whitespace())?;
            if self.collected.len() < start + 2 {
                return None;
            }
            self.collected.drain(..start + 2);
            self.started = true;
        }
        let start = self
            .collected
            .iter()
            .position(|b| !b.is_ascii_whitespace() && *b != b',')?;
        self.collected.drain(..start);
        if self.collected.first() == Some(&b']') {
            return Some(Next::End);
        }
        let mut items = serde_json::Deserializer::from_slice(&self.collected).into_iter::<Value>();
        match items.next() {
            Some(Ok(item)) => {
                let used = items.byte_offset();
                self.collected.drain(..used);
                Some(Next::Item(item))
            }
            Some(Err(e)) if e.is_eof() => None,
            Some(Err(e)) => {
                log::warn!("unreadable item on the live connection: {e}");
                self.collected.clear();
                None
            }
            None => None,
        }
    }
}
