//! Parsing a source file with tree-sitter, by the grammar its extension names.

use std::path::Path;

use tree_sitter::{Node, Parser, Tree};
use tree_sitter_language::LanguageFn;

/// A language the `code` commands read. Grammars reuse node kinds across languages, so syntax.rs looks a node up by
/// its kind and its language together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Rust,
    TypeScript,
    Tsx,
    JavaScript,
    Python,
    Go,
    Java,
    Kotlin,
    C,
    Cpp,
    CSharp,
    Ruby,
    Php,
    Swift,
    Shell,
}

/// A language's name in messages, the file extensions written in it, and its grammar.
struct LanguageEntry {
    language: Language,
    name: &'static str,
    extensions: &'static [&'static str],
    grammar: LanguageFn,
}

/// Every language the `code` commands read. A `.h` header is parsed as C++, which also reads C headers.
const LANGUAGES: &[LanguageEntry] = &[
    LanguageEntry { language: Language::Rust, name: "Rust", extensions: &["rs"], grammar: tree_sitter_rust::LANGUAGE },
    LanguageEntry {
        language: Language::TypeScript,
        name: "TypeScript",
        extensions: &["ts", "mts", "cts"],
        grammar: tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
    },
    LanguageEntry { language: Language::Tsx, name: "TSX", extensions: &["tsx"], grammar: tree_sitter_typescript::LANGUAGE_TSX },
    LanguageEntry {
        language: Language::JavaScript,
        name: "JavaScript",
        extensions: &["js", "jsx", "mjs", "cjs"],
        grammar: tree_sitter_javascript::LANGUAGE,
    },
    LanguageEntry { language: Language::Python, name: "Python", extensions: &["py", "pyi"], grammar: tree_sitter_python::LANGUAGE },
    LanguageEntry { language: Language::Go, name: "Go", extensions: &["go"], grammar: tree_sitter_go::LANGUAGE },
    LanguageEntry { language: Language::Java, name: "Java", extensions: &["java"], grammar: tree_sitter_java::LANGUAGE },
    LanguageEntry { language: Language::Kotlin, name: "Kotlin", extensions: &["kt", "kts"], grammar: tree_sitter_kotlin_ng::LANGUAGE },
    LanguageEntry { language: Language::C, name: "C", extensions: &["c"], grammar: tree_sitter_c::LANGUAGE },
    LanguageEntry {
        language: Language::Cpp,
        name: "C++",
        extensions: &["cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h"],
        grammar: tree_sitter_cpp::LANGUAGE,
    },
    LanguageEntry { language: Language::CSharp, name: "C#", extensions: &["cs"], grammar: tree_sitter_c_sharp::LANGUAGE },
    LanguageEntry { language: Language::Ruby, name: "Ruby", extensions: &["rb"], grammar: tree_sitter_ruby::LANGUAGE },
    LanguageEntry { language: Language::Php, name: "PHP", extensions: &["php"], grammar: tree_sitter_php::LANGUAGE_PHP },
    LanguageEntry { language: Language::Swift, name: "Swift", extensions: &["swift"], grammar: tree_sitter_swift::LANGUAGE },
    LanguageEntry { language: Language::Shell, name: "shell", extensions: &["sh", "bash"], grammar: tree_sitter_bash::LANGUAGE },
];

/// The languages' names for a message, the last two joined by `conjunction`: `Rust, TypeScript, … and shell`.
pub fn language_names(conjunction: &str) -> String {
    let names: Vec<&str> = LANGUAGES.iter().map(|l| l.name).collect();
    let (last, rest) = names.split_last().expect("LANGUAGES is not empty");
    format!("{} {conjunction} {last}", rest.join(", "))
}

/// A parsed file: its text, its language and its syntax tree.
pub struct Source {
    pub text: String,
    pub language: Language,
    pub tree: Tree,
}

impl Source {
    /// The text `node` spans.
    pub fn text_of(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }
}

/// The language of the file at `path` by its extension; None for a file in a language no entry of LANGUAGES has.
fn entry(path: &Path) -> Option<&'static LanguageEntry> {
    let extension = path.extension()?.to_str()?;
    LANGUAGES.iter().find(|l| l.extensions.contains(&extension))
}

/// Whether the file at `path` is in a language the `code` commands read.
pub fn is_source(path: &Path) -> bool {
    entry(path).is_some()
}

/// `text`, the content of the file at `path`, parsed; None when it is in no language of LANGUAGES.
pub fn parse(path: &Path, text: String) -> Option<Source> {
    let entry = entry(path)?;
    let mut parser = Parser::new();
    parser.set_language(&entry.grammar.into()).ok()?;
    let tree = parser.parse(&text, None)?;
    Some(Source { text, language: entry.language, tree })
}
