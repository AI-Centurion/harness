//! `harness code def`: a definition's whole text, numbered.

use std::path::Path;

use super::files;
use super::source::Source;
use super::syntax::{self, Def};

/// The definitions `query` names under `dir`, each as `path:first-last` and its numbered lines, with a blank line
/// between them.
pub fn def(dir: &Path, query: &str) -> Result<String, String> {
    let (owner, name) = match query.rsplit_once("::").or_else(|| query.rsplit_once('.')) {
        Some((owner, name)) => (Some(owner), name),
        None => (None, query),
    };
    let owned_by = |d: &Def, source: &Source| {
        owner.is_none_or(|o| syntax::enclosing(d.span).is_some_and(|e| e.name(source) == o))
    };
    let mut blocks = Vec::new();
    for (path, source) in files::sources_containing(dir, name)? {
        let found = syntax::definitions(&source).into_iter().map(|(_, d)| d);
        for d in found.filter(|d| !d.is_impl() && d.name(&source) == name && owned_by(d, &source)) {
            blocks.push(numbered(&path, &source, &d));
        }
    }
    if blocks.is_empty() {
        return Err(format!(
            "No definition of {query} in the Rust, TypeScript and TSX files under {}.",
            dir.display()
        ));
    }
    Ok(blocks.join("\n\n"))
}

/// `def` from its doc comments to its end, headed `path:first-last`, each line after its number.
fn numbered(path: &Path, source: &Source, def: &Def) -> String {
    let (first, last) = (def.doc_start(), def.end());
    let width = (last + 1).to_string().len();
    let lines = source
        .text
        .lines()
        .enumerate()
        .skip(first)
        .take(last + 1 - first);
    let body: Vec<String> = lines
        .map(|(i, line)| format!("{:>width$}  {line}", i + 1))
        .collect();
    format!(
        "{}:{}-{}\n{}",
        path.display(),
        first + 1,
        last + 1,
        body.join("\n")
    )
}
