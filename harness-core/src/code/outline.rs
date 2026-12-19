//! `harness code outline`: a file's definitions, nested.

use std::path::Path;

use super::{source, syntax};

/// The definitions in `file` under `dir`, one a line, each indented two spaces for each definition it sits in:
/// `impl Foo 10-80`, then `  fn bar 12-30`.
pub fn outline(dir: &Path, file: &str) -> Result<String, String> {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
    let source = source::parse(&path, text)
        .ok_or_else(|| format!("{file} is not a Rust, TypeScript or TSX file."))?;
    let lines: Vec<String> = syntax::definitions(&source)
        .iter()
        .map(|(depth, d)| {
            format!(
                "{}{} {}-{}",
                "  ".repeat(*depth),
                d.label(&source),
                d.span.start_position().row + 1,
                d.end() + 1
            )
        })
        .collect();
    if lines.is_empty() {
        return Err(format!("{file} has no definitions."));
    }
    Ok(lines.join("\n"))
}
