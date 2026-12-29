//! Telling whether a node is a definition, and finding its name and the text it spans.

use tree_sitter::Node;

use super::keyword::keyword;
use super::{declarator, Def};
use crate::code::source::Language;

/// The definition `node` is in `language`, if it is one. Only named nodes count: Ruby's `class` keyword token has the
/// same kind as its class node.
pub fn definition(language: Language, node: Node) -> Option<Def> {
    if !node.is_named() {
        return None;
    }
    let keyword = keyword(language, node)?;
    let name = name(language, node)?;
    is_worth_listing(language, node, name).then(|| Def { keyword, name, node, span: span(node) })
}

/// The node of the definition's name; for an impl block, its type.
fn name(language: Language, node: Node) -> Option<Node> {
    use Language::*;
    match (language, node.kind()) {
        (C | Cpp, "function_definition" | "declaration" | "field_declaration" | "type_definition") => declarator::name(node),
        (Kotlin, "property_declaration") => kotlin_property_name(node),
        (Swift, "property_declaration") => node.child_by_field_name("name")?.child_by_field_name("bound_identifier"),
        (Php, "const_element") => node.named_child(0),
        _ => node.child_by_field_name(name_field(language, node.kind())),
    }
}

/// The field that holds the name of a definition of kind `kind`: `type` for a Rust impl block's type and a Kotlin
/// alias, `left` for an assignment, else `name`.
fn name_field(language: Language, kind: &str) -> &'static str {
    use Language::*;
    match (language, kind) {
        (Rust, "impl_item") | (Kotlin, "type_alias") => "type",
        (Python | Ruby, "assignment") => "left",
        _ => "name",
    }
}

/// The name of a Kotlin `val` or `var`, inside its variable declaration.
fn kotlin_property_name(node: Node) -> Option<Node> {
    let variable = node.named_children(&mut node.walk()).find(|c| c.kind() == "variable_declaration")?;
    variable.named_child(0)
}

/// Whether a node of a definition's kind defines something worth listing: a module with a body, a type with its
/// members rather than a mention of it, and a variable or constant at the top of the file (or, in JavaScript and
/// TypeScript, one whose value is a function, such as a component or a handler inside one).
fn is_worth_listing(language: Language, node: Node, name: Node) -> bool {
    use Language::*;
    match (language, node.kind()) {
        (Rust, "mod_item") | (C | Cpp, "struct_specifier" | "union_specifier" | "enum_specifier" | "class_specifier") => {
            node.child_by_field_name("body").is_some()
        }
        (TypeScript | Tsx | JavaScript, "variable_declarator") => is_listed_javascript_variable(node, name),
        (Python, "assignment") => name.kind() == "identifier" && is_python_module_assignment(node),
        (Ruby, "assignment") => name.kind() == "constant",
        _ => is_top_level_if_required(language, node),
    }
}

/// Whether a JavaScript or TypeScript variable is a plain name at the top of the file or holds a function.
fn is_listed_javascript_variable(node: Node, name: Node) -> bool {
    let top = matches!(node.parent().and_then(parent_kind), Some("program" | "export_statement"));
    let value = node.child_by_field_name("value").map(|v| v.kind());
    name.kind() == "identifier" && (top || matches!(value, Some("arrow_function" | "function_expression" | "function")))
}

/// Whether a Python assignment is a statement of its own at the top of the module.
fn is_python_module_assignment(node: Node) -> bool {
    node.parent().is_some_and(|p| p.kind() == "expression_statement" && parent_kind(p) == Some("module"))
}

/// Whether a variable of a language that lists only top-level ones (Go, Kotlin, Swift, shell, C and C++) is at the
/// top of the file, outside any function; true for a node of any other kind.
fn is_top_level_if_required(language: Language, node: Node) -> bool {
    use Language::*;
    let ancestors = || std::iter::successors(node.parent(), |n| n.parent());
    match (language, node.kind()) {
        (Go, "const_spec" | "var_spec") => {
            ancestors().find(|n| n.kind().ends_with("_declaration")).and_then(parent_kind) == Some("source_file")
        }
        (Kotlin | Swift, "property_declaration") => parent_kind(node) == Some("source_file"),
        (Shell, "variable_assignment") => {
            let statement = node.parent().filter(|p| p.kind() == "declaration_command").unwrap_or(node);
            parent_kind(statement) == Some("program")
        }
        (C | Cpp, "declaration") => !ancestors().any(|n| n.kind() == "compound_statement"),
        _ => true,
    }
}

fn parent_kind<'t>(node: Node<'t>) -> Option<&'t str> {
    node.parent().map(|p| p.kind())
}

/// The text a definition spans: the statement around a constant or type that is the only one it declares, and then
/// an `export`, Python decorators or a C++ `template<…>` before it.
fn span(node: Node) -> Node {
    let statement_kinds = [
        "variable_declarator",
        "assignment",
        "const_spec",
        "var_spec",
        "type_spec",
        "type_alias",
        "const_element",
        "variable_assignment",
    ];
    let mut span = node;
    if statement_kinds.contains(&node.kind()) {
        span = node.parent().filter(|p| p.named_child_count() == 1 && p.kind() != "program").unwrap_or(node);
    }
    while let Some(wrapper) = span.parent().filter(|p| matches!(p.kind(), "export_statement" | "decorated_definition" | "template_declaration")) {
        span = wrapper;
    }
    span
}
