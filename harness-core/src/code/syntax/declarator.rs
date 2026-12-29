//! C and C++ declarators: in `char *name_of(…)` or `int Store::take(…)` the name sits under the declarator of a
//! pointer, a function or a reference rather than in a field of the definition.

use tree_sitter::Node;

/// `node`'s declarator, that one's declarator, and so on down to the name.
pub fn chain(node: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(inner(node), |d| inner(*d))
}

/// The declared name: an identifier, a `Foo::bar`, a `~Foo`, an operator or a typedef's type name.
pub fn name(node: Node) -> Option<Node> {
    let last = chain(node).last()?;
    let names = ["identifier", "field_identifier", "qualified_identifier", "destructor_name", "operator_name", "type_identifier"];
    names.contains(&last.kind()).then_some(last)
}

/// The declarator directly under `node`; a reference or parenthesized declarator holds it without a field name.
fn inner(node: Node) -> Option<Node> {
    node.child_by_field_name("declarator").or_else(|| match node.kind() {
        "reference_declarator" | "parenthesized_declarator" => node.named_child(0),
        _ => None,
    })
}
