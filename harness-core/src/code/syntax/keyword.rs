//! The word that introduces each kind of definition in each language: `fn`, `def`, `func`, `fun`, `class`…

use tree_sitter::Node;

use super::declarator;
use crate::code::source::Language::{self, *};

/// The word that introduces the definition `node` would be in `language`, by its kind; None for a kind that is no
/// definition. Where the language has no such word, one that says what it is: `function`, `method`, `variable`.
pub fn keyword(language: Language, node: Node) -> Option<&'static str> {
    let written_word = match node.kind() {
        "class_declaration" => type_word(language, node),
        _ => declaration_word(language, node),
    };
    written_word.or_else(|| fixed_word(language, node.kind()))
}

/// The languages that share a table of node kinds and the word for each.
type FixedWords = (&'static [Language], &'static [(&'static str, &'static str)]);

/// The kinds whose word is always the same, by language. C++ reads both C's table and its own.
const FIXED_WORDS: &[FixedWords] = &[
    (
        &[Rust],
        &[
            ("function_item", "fn"),
            ("function_signature_item", "fn"),
            ("struct_item", "struct"),
            ("enum_item", "enum"),
            ("union_item", "union"),
            ("trait_item", "trait"),
            ("type_item", "type"),
            ("impl_item", "impl"),
            ("mod_item", "mod"),
            ("const_item", "const"),
            ("static_item", "static"),
            ("macro_definition", "macro_rules!"),
        ],
    ),
    (
        &[TypeScript, Tsx, JavaScript],
        &[
            ("enum_declaration", "enum"),
            ("type_alias_declaration", "type"),
            ("function_declaration", "function"),
            ("generator_function_declaration", "function"),
            ("function_signature", "function"),
            ("class_declaration", "class"),
            ("abstract_class_declaration", "class"),
            ("interface_declaration", "interface"),
            ("internal_module", "namespace"),
            ("method_definition", "method"),
            ("method_signature", "method"),
            ("abstract_method_signature", "method"),
        ],
    ),
    (&[Python], &[("function_definition", "def"), ("class_definition", "class"), ("assignment", "variable")]),
    (
        &[Go],
        &[
            ("function_declaration", "func"),
            ("method_declaration", "func"),
            ("method_elem", "func"),
            ("type_spec", "type"),
            ("type_alias", "type"),
            ("const_spec", "const"),
            ("var_spec", "var"),
        ],
    ),
    (
        &[Java],
        &[
            ("class_declaration", "class"),
            ("interface_declaration", "interface"),
            ("enum_declaration", "enum"),
            ("record_declaration", "record"),
            ("annotation_type_declaration", "@interface"),
            ("method_declaration", "method"),
            ("constructor_declaration", "constructor"),
        ],
    ),
    (&[Kotlin], &[("object_declaration", "object"), ("function_declaration", "fun"), ("type_alias", "typealias")]),
    (
        &[C, Cpp],
        &[
            ("function_definition", "function"),
            ("struct_specifier", "struct"),
            ("union_specifier", "union"),
            ("enum_specifier", "enum"),
            ("type_definition", "typedef"),
            ("preproc_def", "#define"),
            ("preproc_function_def", "#define"),
        ],
    ),
    (
        &[Cpp],
        &[("class_specifier", "class"), ("namespace_definition", "namespace"), ("alias_declaration", "using"), ("concept_definition", "concept")],
    ),
    (
        &[CSharp],
        &[
            ("class_declaration", "class"),
            ("struct_declaration", "struct"),
            ("interface_declaration", "interface"),
            ("enum_declaration", "enum"),
            ("record_declaration", "record"),
            ("delegate_declaration", "delegate"),
            ("namespace_declaration", "namespace"),
            ("file_scoped_namespace_declaration", "namespace"),
            ("method_declaration", "method"),
            ("constructor_declaration", "constructor"),
            ("property_declaration", "property"),
        ],
    ),
    (&[Ruby], &[("method", "def"), ("singleton_method", "def"), ("class", "class"), ("module", "module"), ("assignment", "constant")]),
    (
        &[Php],
        &[
            ("function_definition", "function"),
            ("method_declaration", "function"),
            ("class_declaration", "class"),
            ("interface_declaration", "interface"),
            ("trait_declaration", "trait"),
            ("enum_declaration", "enum"),
            ("namespace_definition", "namespace"),
            ("const_element", "const"),
        ],
    ),
    (
        &[Swift],
        &[
            ("protocol_declaration", "protocol"),
            ("function_declaration", "func"),
            ("protocol_function_declaration", "func"),
            ("typealias_declaration", "typealias"),
        ],
    ),
    (&[Shell], &[("function_definition", "function")]),
];

/// The word FIXED_WORDS gives a node of kind `kind` in `language`.
fn fixed_word(language: Language, kind: &str) -> Option<&'static str> {
    let tables = FIXED_WORDS.iter().filter(|(languages, _)| languages.contains(&language));
    tables.flat_map(|(_, words)| words.iter()).find(|(k, _)| *k == kind).map(|(_, word)| *word)
}

/// The word of a Kotlin or Swift type declaration, which one kind covers: `interface`, `struct`, `extension`…
fn type_word(language: Language, node: Node) -> Option<&'static str> {
    match language {
        Kotlin => Some(word_among(node, &["interface"]).unwrap_or("class")),
        Swift => word_among(node, &["class", "struct", "enum", "extension", "actor"]),
        _ => None,
    }
}

/// The word of a variable, property or C declaration, which the source spells out (`let`, `val`, `export`) or which
/// depends on what it declares.
fn declaration_word(language: Language, node: Node) -> Option<&'static str> {
    match (language, node.kind()) {
        (TypeScript | Tsx | JavaScript, "variable_declarator") => Some(word_among(node.parent()?, &["let", "var"]).unwrap_or("const")),
        (Kotlin, "property_declaration") => word_among(node, &["val", "var"]),
        (Swift, "property_declaration") => word_among(node.named_child(0)?, &["let", "var"]),
        (Shell, "variable_assignment") => Some(shell_assignment_word(node)),
        (C | Cpp, "declaration" | "field_declaration") => c_declaration_word(node),
        _ => None,
    }
}

/// A shell variable's word: `export`, `local`, `declare`, `readonly` or `typeset` before it, or else `variable`.
fn shell_assignment_word(node: Node) -> &'static str {
    let command = node.parent().filter(|p| p.kind() == "declaration_command");
    command.and_then(|p| word_among(p, &["export", "local", "declare", "readonly", "typeset"])).unwrap_or("variable")
}

/// A C or C++ declaration's word: `function` for a function's, `variable` for another outside a class, and None for
/// a class's field.
fn c_declaration_word(node: Node) -> Option<&'static str> {
    match node.kind() {
        _ if declarator::declares_function(node) => Some("function"),
        "declaration" => Some("variable"),
        _ => None,
    }
}

/// The first of `words` that is one of `node`'s keyword tokens.
fn word_among(node: Node, words: &[&'static str]) -> Option<&'static str> {
    node.children(&mut node.walk()).filter(|c| !c.is_named()).find_map(|c| words.iter().find(|w| **w == c.kind()).copied())
}
