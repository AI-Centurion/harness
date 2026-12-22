//! The definitions in a parsed file's syntax tree: functions, methods, types, impl blocks, classes and components.

use tree_sitter::Node;

use super::source::Source;

/// A definition: the word that introduces it (`fn`, `class`, `const`…), the node of its name (for an impl block, its
/// type), and the node it spans, which takes in an `export` before it.
pub struct Def<'t> {
    pub keyword: &'static str,
    pub name: Node<'t>,
    pub span: Node<'t>,
}

impl Def<'_> {
    /// Whether it is an impl block, which a type's name does not find and whose type is a use of that type.
    pub fn is_impl(&self) -> bool {
        self.keyword == "impl"
    }

    /// The name it is found by: for `impl<T> Display for Foo<T>`, `Foo`.
    pub fn name<'s>(&self, source: &'s Source) -> &'s str {
        source.text_of(base_type(self.name))
    }

    /// How a listing shows it: `fn take_slot`, `impl Display for Foo<T>`, `const QueueColumn`.
    pub fn label(&self, source: &Source) -> String {
        let name = source.text_of(self.name);
        match self.span.child_by_field_name("trait") {
            Some(t) if self.is_impl() => format!("impl {} for {name}", source.text_of(t)),
            _ => format!("{} {name}", self.keyword),
        }
    }

    /// The first line, counting from 0, of its doc comments and attributes, or of the definition itself without them.
    pub fn doc_start(&self) -> usize {
        let mut first = self.span;
        while let Some(prev) = first.prev_sibling() {
            let adjoining = prev.end_position().row + 1 >= first.start_position().row;
            if !adjoining
                || !matches!(
                    prev.kind(),
                    "line_comment" | "block_comment" | "comment" | "attribute_item"
                )
            {
                break;
            }
            first = prev;
        }
        first.start_position().row
    }

    /// The line, counting from 0, it ends on.
    pub fn end(&self) -> usize {
        self.span.end_position().row
    }
}

/// The type's own name under its generic arguments and path: `Foo` for `Foo<T>` or `crate::Foo`.
fn base_type(mut node: Node) -> Node {
    while let Some(inner) = match node.kind() {
        "generic_type" => node.child_by_field_name("type"),
        "scoped_type_identifier" => node.child_by_field_name("name"),
        _ => None,
    } {
        node = inner;
    }
    node
}

/// The word that introduces a definition of node kind `kind`; None for a node that is no definition.
fn keyword(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "function_item" | "function_signature_item" => "fn",
        "struct_item" => "struct",
        "enum_item" | "enum_declaration" => "enum",
        "union_item" => "union",
        "trait_item" => "trait",
        "type_item" | "type_alias_declaration" => "type",
        "impl_item" => "impl",
        "mod_item" => "mod",
        "const_item" => "const",
        "static_item" => "static",
        "macro_definition" => "macro_rules!",
        "function_declaration" | "generator_function_declaration" | "function_signature" => {
            "function"
        }
        "class_declaration" | "abstract_class_declaration" => "class",
        "interface_declaration" => "interface",
        "internal_module" => "namespace",
        "method_definition" | "method_signature" | "abstract_method_signature" => "method",
        _ => return None,
    })
}

/// The definition `node` is, if it is one.
pub fn definition(node: Node) -> Option<Def> {
    if node.kind() == "variable_declarator" {
        return variable(node);
    }
    let keyword = keyword(node.kind())?;
    // `mod foo;` only points at the file that defines the module.
    if keyword == "mod" && node.child_by_field_name("body").is_none() {
        return None;
    }
    let name = node.child_by_field_name(if keyword == "impl" { "type" } else { "name" })?;
    Some(Def {
        keyword,
        name,
        span: exported(node),
    })
}

/// A `const`, `let` or `var` that defines something: one at the top of the file, or one whose value is a function,
/// such as a component or a handler inside one.
fn variable(node: Node) -> Option<Def> {
    let declaration = node.parent()?;
    let top = declaration
        .parent()
        .is_some_and(|p| matches!(p.kind(), "program" | "export_statement"));
    let value = node.child_by_field_name("value").map(|v| v.kind());
    let function = matches!(
        value,
        Some("arrow_function" | "function_expression" | "function")
    );
    let name = node
        .child_by_field_name("name")
        .filter(|n| n.kind() == "identifier")?;
    let keyword = match declaration.child(0).map(|c| c.kind()) {
        Some("let") => "let",
        Some("var") => "var",
        _ => "const",
    };
    (top || function).then(|| Def {
        keyword,
        name,
        span: exported(declaration),
    })
}

/// `node`, or the `export` statement around it.
fn exported(node: Node) -> Node {
    node.parent()
        .filter(|p| p.kind() == "export_statement")
        .unwrap_or(node)
}

/// Every definition in `source` in the order they start, each with how many definitions it sits in.
pub fn definitions(source: &Source) -> Vec<(usize, Def<'_>)> {
    let mut found = Vec::new();
    collect(source.tree.root_node(), 0, &mut found);
    found
}

fn collect<'t>(node: Node<'t>, depth: usize, found: &mut Vec<(usize, Def<'t>)>) {
    let def = definition(node);
    let inner = depth + usize::from(def.is_some());
    if let Some(def) = def {
        found.push((depth, def));
    }
    for child in node.children(&mut node.walk()) {
        collect(child, inner, found);
    }
}

/// The innermost definition `node` sits in, not counting one it names.
pub fn enclosing(node: Node) -> Option<Def> {
    std::iter::successors(node.parent(), |n| n.parent())
        .filter_map(definition)
        .find(|d| d.name.id() != node.id())
}
