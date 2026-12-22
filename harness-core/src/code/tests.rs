//! `code def`, `code refs` and `code outline` on small Rust and TSX files in a temporary git repository.

use super::*;
use std::path::PathBuf;

const RUST: &str = "\
/// A slot.
#[derive(Debug)]
pub struct Slot {
    id: u32,
}

impl Slot {
    /// Makes one.
    pub fn new(id: u32) -> Slot {
        Slot { id }
    }
}

impl std::fmt::Display for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, \"{}\", self.id)
    }
}

pub fn take_slot() -> Slot {
    Slot::new(1)
}

mod take_slot;
";

const TSX: &str = "\
import { take } from './take';

export const LIMIT = 3;

interface Props {
  slots: number;
}

// Shows the slots.
export function Slots({ slots }: Props) {
  const onClick = () => take(LIMIT);
  return <button onClick={onClick}>{slots}</button>;
}

export const Panel = (props: Props) => <Slots slots={props.slots} />;

class Store {
  take(n: number) {
    return n;
  }
}
";

/// A git repository for test `name` holding `src/slot.rs` and `web/slots.tsx`, and an ignored `target/slot.rs`.
fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-code-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        ("src/slot.rs", RUST),
        ("web/slots.tsx", TSX),
        ("target/slot.rs", RUST),
        (".gitignore", "target\n"),
    ] {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    crate::git::run("git", &dir, &["init", "-q"]).unwrap();
    dir
}

#[test]
fn def_prints_a_rust_function_with_its_numbered_lines() {
    let dir = repo("def-fn");
    assert_eq!(
        def(&dir, "take_slot").unwrap(),
        "src/slot.rs:20-22\n20  pub fn take_slot() -> Slot {\n21      Slot::new(1)\n22  }"
    );
}

#[test]
fn def_takes_in_doc_comments_and_attributes_and_skips_impl_blocks() {
    let dir = repo("def-struct");
    let out = def(&dir, "Slot").unwrap();
    assert!(
        out.starts_with(
            "src/slot.rs:1-5\n1  /// A slot.\n2  #[derive(Debug)]\n3  pub struct Slot {"
        ),
        "{out}"
    );
    assert!(!out.contains("impl"), "{out}");
}

#[test]
fn def_finds_a_method_by_its_owner() {
    let dir = repo("def-method");
    assert_eq!(
        def(&dir, "Slot::new").unwrap().lines().next(),
        Some("src/slot.rs:8-11")
    );
    assert_eq!(
        def(&dir, "Store.take").unwrap().lines().next(),
        Some("web/slots.tsx:18-20")
    );
    assert!(def(&dir, "Other::new").is_err());
}

#[test]
fn def_finds_tsx_functions_components_interfaces_and_constants() {
    let dir = repo("def-tsx");
    assert!(def(&dir, "Slots")
        .unwrap()
        .starts_with("web/slots.tsx:9-13\n 9  // Shows the slots.\n10  export function Slots("));
    assert!(def(&dir, "Panel")
        .unwrap()
        .starts_with("web/slots.tsx:15-15\n15  export const Panel = "));
    assert!(def(&dir, "Props")
        .unwrap()
        .starts_with("web/slots.tsx:5-7\n5  interface Props {"));
    assert!(def(&dir, "LIMIT")
        .unwrap()
        .starts_with("web/slots.tsx:3-3\n"));
    assert!(def(&dir, "onClick")
        .unwrap()
        .starts_with("web/slots.tsx:11-11\n"));
}

#[test]
fn def_of_an_unknown_name_fails() {
    let dir = repo("def-none");
    assert!(def(&dir, "nothing_here")
        .unwrap_err()
        .starts_with("No definition of nothing_here in "));
}

#[test]
fn refs_lists_each_use_with_the_definition_it_is_in_but_not_the_definition() {
    let dir = repo("refs");
    assert_eq!(
        refs(&dir, "Slot").unwrap(),
        [
            "src/slot.rs:7  -  impl Slot {",
            "src/slot.rs:9  fn new  pub fn new(id: u32) -> Slot {",
            "src/slot.rs:10  fn new  Slot { id }",
            "src/slot.rs:14  -  impl std::fmt::Display for Slot {",
            "src/slot.rs:20  fn take_slot  pub fn take_slot() -> Slot {",
            "src/slot.rs:21  fn take_slot  Slot::new(1)",
        ]
        .join("\n")
    );
    assert_eq!(
        refs(&dir, "LIMIT").unwrap(),
        "web/slots.tsx:11  const onClick  const onClick = () => take(LIMIT);"
    );
    assert_eq!(refs(&dir, "Slots").unwrap(), "web/slots.tsx:15  const Panel  export const Panel = (props: Props) => <Slots slots={props.slots} />;");
}

#[test]
fn outline_nests_definitions_with_their_line_ranges() {
    let dir = repo("outline");
    assert_eq!(
        outline(&dir, "src/slot.rs").unwrap(),
        "struct Slot 3-5\nimpl Slot 7-12\n  fn new 9-11\nimpl std::fmt::Display for Slot 14-18\n  fn fmt 15-17\nfn take_slot 20-22"
    );
    assert_eq!(
        outline(&dir, "web/slots.tsx").unwrap(),
        "const LIMIT 3-3\ninterface Props 5-7\nfunction Slots 10-13\n  const onClick 11-11\nconst Panel 15-15\nclass Store 17-21\n  method take 18-20"
    );
}

#[test]
fn outline_of_a_file_it_cannot_read_fails() {
    let dir = repo("outline-bad");
    assert!(outline(&dir, "missing.rs")
        .unwrap_err()
        .starts_with("missing.rs: "));
    std::fs::write(dir.join("notes.md"), "# x").unwrap();
    assert_eq!(
        outline(&dir, "notes.md").unwrap_err(),
        "notes.md is not a Rust, TypeScript or TSX file."
    );
}
