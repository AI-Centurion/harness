//! Parsing a Rust, TypeScript or TSX file with tree-sitter.

use std::path::Path;

use tree_sitter::{Language, Node, Parser, Tree};

/// A parsed file: its text and its syntax tree.
pub struct Source {
    pub text: String,
    pub tree: Tree,
}

impl Source {
    /// The text `node` spans.
    pub fn text_of(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }
}

/// The grammar of the file at `path` by its extension; None for a file in another language.
pub fn language(path: &Path) -> Option<Language> {
    match path.extension()?.to_str()? {
        "rs" => Some(tree_sitter_rust::LANGUAGE.into()),
        "ts" | "mts" | "cts" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        _ => None,
    }
}

/// `text`, the content of the file at `path`, parsed; None when it is in no language `language` knows.
pub fn parse(path: &Path, text: String) -> Option<Source> {
    let mut parser = Parser::new();
    parser.set_language(&language(path)?).ok()?;
    let tree = parser.parse(&text, None)?;
    Some(Source { text, tree })
}
