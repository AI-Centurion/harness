//! `harness code def|refs|outline`: reading Rust, TypeScript and TSX code by its definitions, so an agent gets a
//! function's whole body, the places a name is used, or a file's layout without searching and then printing line
//! ranges. `def` and `refs` search the files git lists under the current folder (files.rs); syntax.rs parses them.

mod files;
mod syntax;

use std::path::Path;

use syntax::{Def, Source};

/// `harness code def <name>`: every definition of `<name>`, or of `<Owner>::<name>` (also `<Owner>.<name>`) for one
/// in the impl block, trait or class `<Owner>`, with its doc comments and numbered lines.
pub fn def_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code def", def)
}

/// `harness code refs <name>`: one line for each line that uses `<name>` other than to define it.
pub fn refs_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code refs", refs)
}

/// `harness code outline <file>`: the file's definitions, nested, with their line ranges.
pub fn outline_cli(args: &[String]) -> i32 {
    with_one_arg(args, "code outline", outline)
}

/// Runs `run` on the current folder and the command's one argument, or fails with command `name`'s usage.
fn with_one_arg(args: &[String], name: &str, run: fn(&Path, &str) -> Result<String, String>) -> i32 {
    let [arg] = args else {
        eprintln!("{}", crate::usage(name));
        return 2;
    };
    crate::print(std::env::current_dir().map_err(|e| e.to_string()).and_then(|dir| run(&dir, arg)))
}

/// The definitions `query` names under `dir`, each as `path:first-last` and its numbered lines, with a blank line
/// between them.
pub fn def(dir: &Path, query: &str) -> Result<String, String> {
    let (owner, name) = match query.rsplit_once("::").or_else(|| query.rsplit_once('.')) {
        Some((owner, name)) => (Some(owner), name),
        None => (None, query),
    };
    let owned_by = |d: &Def, source: &Source| owner.is_none_or(|o| syntax::enclosing(d.span).is_some_and(|e| e.name(source) == o));
    let mut blocks = Vec::new();
    for (path, source) in files::sources_containing(dir, name)? {
        let found = syntax::definitions(&source).into_iter().map(|(_, d)| d);
        for d in found.filter(|d| d.keyword != "impl" && d.name(&source) == name && owned_by(d, &source)) {
            blocks.push(numbered(&path, &source, &d));
        }
    }
    if blocks.is_empty() {
        return Err(format!("No definition of {query} in the Rust, TypeScript and TSX files under {}.", dir.display()));
    }
    Ok(blocks.join("\n\n"))
}

/// `def` from its doc comments to its end, headed `path:first-last`, each line after its number.
fn numbered(path: &Path, source: &Source, def: &Def) -> String {
    let (first, last) = (def.doc_start(), def.end());
    let width = (last + 1).to_string().len();
    let lines = source.text.lines().enumerate().skip(first).take(last + 1 - first);
    let body: Vec<String> = lines.map(|(i, line)| format!("{:>width$}  {line}", i + 1)).collect();
    format!("{}:{}-{}\n{}", path.display(), first + 1, last + 1, body.join("\n"))
}

/// Each line under `dir` that uses `name` other than to define it: `path:line  <definition it is in>  <the line>`.
pub fn refs(dir: &Path, name: &str) -> Result<String, String> {
    let mut found = Vec::new();
    for (path, source) in files::sources_containing(dir, name)? {
        let lines: Vec<&str> = source.text.lines().collect();
        let mut last_row = None;
        for node in uses(source.tree.root_node(), &source, name) {
            let row = node.start_position().row;
            if last_row.replace(row) == Some(row) {
                continue;
            }
            let within = syntax::enclosing(node).map_or("-".to_string(), |d| d.label(&source));
            found.push(format!("{}:{}  {within}  {}", path.display(), row + 1, lines[row].trim()));
        }
    }
    if found.is_empty() {
        return Err(format!("No uses of {name} in the Rust, TypeScript and TSX files under {}.", dir.display()));
    }
    Ok(found.join("\n"))
}

/// The identifiers under `node` that are `name`, in order, leaving out the names of definitions other than impl blocks.
fn uses<'t>(node: tree_sitter::Node<'t>, source: &Source, name: &str) -> Vec<tree_sitter::Node<'t>> {
    let is_use = |n: tree_sitter::Node| {
        let defines = n.parent().and_then(syntax::definition).is_some_and(|d| d.keyword != "impl" && d.name.id() == n.id());
        n.child_count() == 0 && n.kind().ends_with("identifier") && source.text_of(n) == name && !defines
    };
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if is_use(n) {
            found.push(n);
        }
        stack.extend(n.children(&mut n.walk()).collect::<Vec<_>>().into_iter().rev());
    }
    found
}

/// The definitions in `file` under `dir`, one a line, each indented two spaces for each definition it sits in:
/// `impl Foo 10-80`, then `  fn bar 12-30`.
pub fn outline(dir: &Path, file: &str) -> Result<String, String> {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
    let source = syntax::parse(&path, text).ok_or_else(|| format!("{file} is not a Rust, TypeScript or TSX file."))?;
    let lines: Vec<String> = syntax::definitions(&source)
        .iter()
        .map(|(depth, d)| format!("{}{} {}-{}", "  ".repeat(*depth), d.label(&source), d.span.start_position().row + 1, d.end() + 1))
        .collect();
    if lines.is_empty() {
        return Err(format!("{file} has no definitions."));
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests;
