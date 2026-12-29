//! `harness code refs`: the lines that use a name.

use std::path::Path;

use tree_sitter::Node;

use super::files;
use super::source::{self, Language, Source};
use super::syntax;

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
            let within = syntax::enclosing(source.language, node).map_or("-".to_string(), |d| d.label(&source));
            found.push(format!("{}:{}  {within}  {}", path.display(), row + 1, lines[row].trim()));
        }
    }
    if found.is_empty() {
        return Err(format!("No uses of {name} in the {} files under {}.", source::language_names("and"), dir.display()));
    }
    Ok(found.join("\n"))
}

/// The identifiers under `node` that are `name`, in order, leaving out the names of definitions other than impl blocks
/// and extensions.
fn uses<'t>(node: Node<'t>, source: &Source, name: &str) -> Vec<Node<'t>> {
    let is_use = |n: Node| {
        n.child_count() == 0
            && is_identifier(source.language, n)
            && source.text_of(n) == name
            && !syntax::names_definition(source.language, n)
    };
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if is_use(n) {
            found.push(n);
        }
        let children: Vec<Node> = n.children(&mut n.walk()).collect();
        stack.extend(children.into_iter().rev());
    }
    found
}

/// Whether the leaf `node` is a name in `language`: any `…identifier` kind, Ruby's `constant`, PHP's `name`, or a
/// shell variable or command name. Comments and strings hold none of these.
fn is_identifier(language: Language, node: Node) -> bool {
    let kind = node.kind();
    kind.ends_with("identifier")
        || match language {
            Language::Ruby => kind == "constant",
            Language::Php => kind == "name",
            Language::Shell => kind == "variable_name" || (kind == "word" && node.parent().is_some_and(|p| p.kind() == "command_name")),
            _ => false,
        }
}
