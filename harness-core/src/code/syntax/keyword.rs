//! The word that introduces each kind of definition in each language: `fn`, `def`, `func`, `fun`, `class`…

use tree_sitter::Node;

use super::declarator;
use crate::code::source::Language;

/// The word that introduces the definition `node` would be in `language`, by its kind; None for a kind that is no
/// definition. Where the language has no such word, one that says what it is: `function`, `method`, `variable`.
pub fn keyword(language: Language, node: Node) -> Option<&'static str> {
    use Language::*;
    match language {
        Rust => rust(node.kind()),
        TypeScript | Tsx | JavaScript => javascript(node),
        Python => python(node.kind()),
        Go => go(node.kind()),
        Java => java(node.kind()),
        Kotlin => kotlin(node),
        C | Cpp => c(language, node),
        CSharp => csharp(node.kind()),
        Ruby => ruby(node.kind()),
        Php => php(node.kind()),
        Swift => swift(node),
        Shell => shell(node),
    }
}

fn rust(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "function_item" | "function_signature_item" => "fn",
        "struct_item" => "struct",
        "enum_item" => "enum",
        "union_item" => "union",
        "trait_item" => "trait",
        "type_item" => "type",
        "impl_item" => "impl",
        "mod_item" => "mod",
        "const_item" => "const",
        "static_item" => "static",
        "macro_definition" => "macro_rules!",
        _ => return None,
    })
}

/// JavaScript, TypeScript and TSX, whose grammars share their kinds.
fn javascript(node: Node) -> Option<&'static str> {
    Some(match node.kind() {
        "enum_declaration" => "enum",
        "type_alias_declaration" => "type",
        "function_declaration" | "generator_function_declaration" | "function_signature" => "function",
        "class_declaration" | "abstract_class_declaration" => "class",
        "interface_declaration" => "interface",
        "internal_module" => "namespace",
        "method_definition" | "method_signature" | "abstract_method_signature" => "method",
        "variable_declarator" => word_among(node.parent()?, &["let", "var"]).unwrap_or("const"),
        _ => return None,
    })
}

fn python(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "function_definition" => "def",
        "class_definition" => "class",
        "assignment" => "variable",
        _ => return None,
    })
}

fn go(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "function_declaration" | "method_declaration" | "method_elem" => "func",
        "type_spec" | "type_alias" => "type",
        "const_spec" => "const",
        "var_spec" => "var",
        _ => return None,
    })
}

fn java(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "class_declaration" => "class",
        "interface_declaration" => "interface",
        "enum_declaration" => "enum",
        "record_declaration" => "record",
        "annotation_type_declaration" => "@interface",
        "method_declaration" => "method",
        "constructor_declaration" => "constructor",
        _ => return None,
    })
}

fn kotlin(node: Node) -> Option<&'static str> {
    Some(match node.kind() {
        "class_declaration" => word_among(node, &["interface"]).unwrap_or("class"),
        "object_declaration" => "object",
        "function_declaration" => "fun",
        "property_declaration" => word_among(node, &["val", "var"])?,
        "type_alias" => "typealias",
        _ => return None,
    })
}

/// C, and C++, which adds classes, namespaces and aliases.
fn c(language: Language, node: Node) -> Option<&'static str> {
    let declares_function = || declarator::chain(node).any(|d| d.kind() == "function_declarator");
    Some(match node.kind() {
        "function_definition" => "function",
        "declaration" | "field_declaration" if declares_function() => "function",
        "declaration" => "variable",
        "struct_specifier" => "struct",
        "union_specifier" => "union",
        "enum_specifier" => "enum",
        "type_definition" => "typedef",
        "preproc_def" | "preproc_function_def" => "#define",
        "class_specifier" if language == Language::Cpp => "class",
        "namespace_definition" if language == Language::Cpp => "namespace",
        "alias_declaration" if language == Language::Cpp => "using",
        "concept_definition" if language == Language::Cpp => "concept",
        _ => return None,
    })
}

fn csharp(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "class_declaration" => "class",
        "struct_declaration" => "struct",
        "interface_declaration" => "interface",
        "enum_declaration" => "enum",
        "record_declaration" => "record",
        "delegate_declaration" => "delegate",
        "namespace_declaration" | "file_scoped_namespace_declaration" => "namespace",
        "method_declaration" => "method",
        "constructor_declaration" => "constructor",
        "property_declaration" => "property",
        _ => return None,
    })
}

fn ruby(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "method" | "singleton_method" => "def",
        "class" => "class",
        "module" => "module",
        "assignment" => "constant",
        _ => return None,
    })
}

fn php(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "function_definition" | "method_declaration" => "function",
        "class_declaration" => "class",
        "interface_declaration" => "interface",
        "trait_declaration" => "trait",
        "enum_declaration" => "enum",
        "namespace_definition" => "namespace",
        "const_element" => "const",
        _ => return None,
    })
}

fn swift(node: Node) -> Option<&'static str> {
    Some(match node.kind() {
        "class_declaration" => word_among(node, &["class", "struct", "enum", "extension", "actor"])?,
        "protocol_declaration" => "protocol",
        "function_declaration" | "protocol_function_declaration" => "func",
        "property_declaration" => word_among(node.named_child(0)?, &["let", "var"])?,
        "typealias_declaration" => "typealias",
        _ => return None,
    })
}

/// A function, or a variable set with `export`, `local`, `declare`, `readonly` or nothing before it.
fn shell(node: Node) -> Option<&'static str> {
    Some(match node.kind() {
        "function_definition" => "function",
        "variable_assignment" => node
            .parent()
            .filter(|p| p.kind() == "declaration_command")
            .and_then(|p| word_among(p, &["export", "local", "declare", "readonly", "typeset"]))
            .unwrap_or("variable"),
        _ => return None,
    })
}

/// The first of `words` that is one of `node`'s keyword tokens.
fn word_among(node: Node, words: &[&'static str]) -> Option<&'static str> {
    node.children(&mut node.walk()).filter(|c| !c.is_named()).find_map(|c| words.iter().find(|w| **w == c.kind()).copied())
}
