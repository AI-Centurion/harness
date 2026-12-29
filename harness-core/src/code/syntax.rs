//! The definitions in a parsed file's syntax tree: functions, methods, types, impl blocks, classes, components and
//! top-level constants. definition.rs tells which nodes are definitions in each language.

mod declarator;
mod definition;
mod keyword;

use tree_sitter::Node;

use super::source::{Language, Source};
pub use definition::definition;

/// A definition: the word that introduces it (`fn`, `def`, `class`, `const`…), the node of its name (for an impl
/// block, its type), the definition's own node, and the node it spans, which takes in an `export`, decorators or a
/// `template<…>` before it.
pub struct Def<'t> {
    pub keyword: &'static str,
    pub name: Node<'t>,
    pub node: Node<'t>,
    pub span: Node<'t>,
}

impl<'t> Def<'t> {
    /// Whether it is a Rust impl block or a Swift extension, which add to a type defined elsewhere: a type's name does
    /// not find it, and its type is a use of that type.
    pub fn adds_to_type(&self) -> bool {
        matches!(self.keyword, "impl" | "extension")
    }

    /// The name it is found by: for `impl<T> Display for Foo<T>`, `Foo`; for `int Store::take(…)`, `take`.
    pub fn name<'s>(&self, source: &'s Source) -> &'s str {
        source.text_of(base_type(self.name))
    }

    /// The name of the type it belongs to: the one it is defined on (a Go method's receiver, the `Store` of C++'s
    /// `Store::take` or of Kotlin's `fun Store.take`), or else the definition it sits in.
    pub fn owner<'s>(&self, source: &'s Source) -> Option<&'s str> {
        match self.stated_owner() {
            Some(owner) => Some(source.text_of(base_type(owner))),
            None => enclosing(source.language, self.span).map(|e| e.name(source)),
        }
    }

    /// The type the definition itself names as its owner, if it does.
    fn stated_owner(&self) -> Option<Node<'t>> {
        // C++'s `app::Store::take`: the scope just before the name.
        if self.name.kind() == "qualified_identifier" {
            let mut name = self.name;
            while let Some(inner) = name.child_by_field_name("name").filter(|n| n.kind() == "qualified_identifier") {
                name = inner;
            }
            return name.child_by_field_name("scope");
        }
        // Go's `func (s *Store) Take()`: the receiver's type.
        if let Some(receiver) = self.node.child_by_field_name("receiver") {
            return receiver.named_child(0)?.child_by_field_name("type");
        }
        // Kotlin's `fun Store.take()`: a type before the name.
        let before_name = |c: &Node| c.end_byte() <= self.name.start_byte();
        let mut cursor = self.node.walk();
        let children = self.node.named_children(&mut cursor).take_while(before_name);
        children.filter(|c| c.kind() == "user_type").last()
    }

    /// How a listing shows it: `fn take_slot`, `impl Display for Foo<T>`, `const QueueColumn`.
    pub fn label(&self, source: &Source) -> String {
        let name = source.text_of(self.name);
        match self.span.child_by_field_name("trait") {
            Some(t) if self.keyword == "impl" => format!("impl {} for {name}", source.text_of(t)),
            _ => format!("{} {name}", self.keyword),
        }
    }

    /// The first line, counting from 0, of its doc comments and attributes, or of the definition itself without them.
    /// Above the first member of a Python or Ruby class, the comments belong to the class, before its body.
    pub fn doc_start(&self) -> usize {
        let comments = ["line_comment", "block_comment", "comment", "documentation_comment", "multiline_comment", "attribute_item"];
        let before = |n: Node<'t>| {
            let body_it_starts = n.parent().filter(|p| p.start_byte() == n.start_byte());
            n.prev_sibling().or_else(|| body_it_starts?.prev_sibling())
        };
        let mut first = self.span;
        while let Some(prev) = before(first) {
            let adjoining = prev.end_position().row + 1 >= first.start_position().row;
            if !adjoining || !comments.contains(&prev.kind()) {
                break;
            }
            first = prev;
        }
        first.start_position().row
    }

    /// The line, counting from 0, it ends on. A C `#define` takes in its line break, which ends it on the next line.
    pub fn end(&self) -> usize {
        let end = self.span.end_position();
        if end.column == 0 && end.row > self.span.start_position().row {
            end.row - 1
        } else {
            end.row
        }
    }
}

/// The type's own name under its generic arguments, pointer and path: `Foo` for `Foo<T>`, `*Foo`, `crate::Foo` or
/// `app::Foo`.
fn base_type(mut node: Node) -> Node {
    while let Some(inner) = match node.kind() {
        "scoped_type_identifier" | "qualified_identifier" | "template_type" | "scope_resolution" | "qualified_name" => {
            node.child_by_field_name("name")
        }
        "generic_type" => node.child_by_field_name("type").or_else(|| last_name(node)),
        "pointer_type" | "generic_name" | "namespace_name" | "user_type" => last_name(node),
        _ => None,
    } {
        node = inner;
    }
    node
}

/// The last of `node`'s children that is not its generic arguments: `Bar` in Swift's `Foo.Bar<T>`.
fn last_name(node: Node) -> Option<Node> {
    let children: Vec<Node> = node.named_children(&mut node.walk()).collect();
    children.into_iter().rev().find(|c| !matches!(c.kind(), "type_arguments" | "type_argument_list"))
}

/// Every definition in `source` in the order they start, each with how many definitions it sits in.
pub fn definitions(source: &Source) -> Vec<(usize, Def<'_>)> {
    let mut found = Vec::new();
    collect(source.language, source.tree.root_node(), 0, &mut found);
    found
}

fn collect<'t>(language: Language, node: Node<'t>, depth: usize, found: &mut Vec<(usize, Def<'t>)>) {
    let def = definition(language, node);
    let inner = depth + usize::from(def.is_some());
    if let Some(def) = def {
        found.push((depth, def));
    }
    for child in node.children(&mut node.walk()) {
        collect(language, child, inner, found);
    }
}

/// The innermost definition `node` sits in, not counting one it names.
pub fn enclosing(language: Language, node: Node) -> Option<Def> {
    let mut around = std::iter::successors(node.parent(), |n| n.parent()).filter_map(|n| definition(language, n));
    around.find(|d| d.name.id() != node.id())
}

/// Whether `node` is the name of the definition it sits in, other than the type of an impl block or extension.
pub fn names_definition(language: Language, node: Node) -> bool {
    let around = std::iter::successors(node.parent(), |n| n.parent()).find_map(|n| definition(language, n));
    around.is_some_and(|d| !d.adds_to_type() && base_type(d.name).id() == node.id())
}
