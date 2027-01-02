//! What every part of the helper shares.

use std::path::PathBuf;

use crate::names::Names;
use crate::protocol::Output;

pub struct Helper {
    pub output: Output,
    pub names: Names,
    /// Holds the session, the names and the downloaded media.
    pub folder: PathBuf,
}

impl Helper {
    /// Says why the account is not linked, and ends the helper.
    pub fn stop(&self, why: &str) -> ! {
        self.output.state("unlinked", why);
        std::process::exit(0)
    }
}
