//! The xz compression both copies get before they are stored: the database shrinks to about a tenth, and an encrypted
//! file does not compress at all, so the encrypted copy is compressed first.

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use liblzma::write::XzEncoder;

/// xz's strongest preset: slower and heavier on memory (up to about 700 MB) than the default, which a job that runs
/// at 3 am can spend.
const PRESET: u32 = 9;

/// Writes `from`, compressed as an .xz file, to `to`.
pub(super) fn xz_file(from: &Path, to: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("Could not compress the database: {e}");
    let mut input = BufReader::new(File::open(from).map_err(err)?);
    let mut encoder = XzEncoder::new(BufWriter::new(File::create(to).map_err(err)?), PRESET);
    std::io::copy(&mut input, &mut encoder).map_err(err)?;
    encoder.finish().map_err(err)?.flush().map_err(err)
}
