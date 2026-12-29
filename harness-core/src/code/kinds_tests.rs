//! `code outline` on a file in each language that holds each kind of definition it lists (testdata/kinds.*), and
//! some it leaves out.

use std::path::PathBuf;

use super::outline;

fn outline_of(file: &str) -> String {
    let testdata = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/code/testdata");
    outline(&testdata, file).unwrap()
}

#[test]
fn rust() {
    assert_eq!(
        outline_of("kinds.rs"),
        "fn plain 1-1\nstruct Point 2-2\nenum Color 3-3\nunion Bits 4-4\ntrait Shape 5-5\n  fn area 5-5\ntype Alias 6-6\n\
         impl Shape for Point 7-7\n  fn area 7-7\nmod inner 8-8\n  const LIMIT 8-8\nstatic COUNT 10-10\nmacro_rules! twice 11-11"
    );
}

#[test]
fn typescript_and_javascript() {
    assert_eq!(
        outline_of("kinds.ts"),
        "enum Color 1-1\ntype Alias 2-2\nfunction plain 3-3\nfunction numbers 4-4\nfunction signature 5-5\nclass Shape 6-9\n\
         \x20 method area 7-7\n  method size 8-8\ninterface Named 10-10\n  method name 10-10\nnamespace Space 11-11\n\
         let counter 12-12\nvar old 13-13\nconst LIMIT 14-14\nfunction outer 16-19\n  const handler 17-17"
    );
    assert_eq!(outline_of("kinds.js"), "const Panel 1-1");
}

#[test]
fn python() {
    assert_eq!(outline_of("kinds.py"), "variable LIMIT 1-1\ndef plain 5-6\nclass Shape 8-9");
}

#[test]
fn go() {
    assert_eq!(
        outline_of("kinds.go"),
        "const Limit 3-3\nvar count 6-6\nvar other 7-7\ntype Shape 10-12\n  func Area 11-11\ntype Alias 14-14\nfunc plain 16-19\nfunc Area 21-21"
    );
}

#[test]
fn java() {
    assert_eq!(
        outline_of("Kinds.java"),
        "class Shape 1-4\n  constructor Shape 2-2\n  method area 3-3\ninterface Named 5-5\nenum Color 6-6\nrecord Point 7-7\n@interface Marker 8-8"
    );
}

#[test]
fn kotlin() {
    assert_eq!(
        outline_of("Kinds.kt"),
        "val limit 1-1\nvar count 2-2\nclass Shape 4-7\n  fun area 6-6\ninterface Named 9-11\n  fun name 10-10\nobject Registry 13-13\ntypealias Alias 15-15"
    );
}

#[test]
fn c() {
    assert_eq!(
        outline_of("kinds.c"),
        "#define LIMIT 1-1\n#define MAX 2-2\nvariable count 3-3\nfunction area 4-4\nstruct point 5-5\nvariable origin 6-6\nunion bits 7-7\n\
         enum color 8-8\ntypedef alias 9-9\nvariable callback 10-10\nfunction plain 11-14"
    );
}

#[test]
fn cpp() {
    assert_eq!(
        outline_of("kinds.cpp"),
        "namespace space 1-6\n  class Shape 2-5\n    function area 3-3\n    function size 4-4\nusing Alias 7-7\nconcept Small 8-8\n\
         function space::Shape::area 9-9\nfunction ref 10-10\nfunction operator== 11-11"
    );
}

#[test]
fn csharp() {
    assert_eq!(
        outline_of("Kinds.cs"),
        "namespace Space 1-12\n  class Shape 2-6\n    constructor Shape 3-3\n    method Area 4-4\n    property Size 5-5\n  struct Point 7-7\n\
         \x20 interface INamed 8-8\n  enum Color 9-9\n  record Pair 10-10\n  delegate Callback 11-11"
    );
}

#[test]
fn ruby() {
    assert_eq!(outline_of("kinds.rb"), "constant LIMIT 1-1\nmodule Space 4-14\n  class Shape 5-13\n    def area 6-8\n    def build 10-12");
}

#[test]
fn php() {
    assert_eq!(
        outline_of("kinds.php"),
        "namespace Space 2-2\nconst LIMIT 4-4\nfunction plain 6-6\nclass Shape 8-10\n  function area 9-9\ninterface Named 11-11\n\
         trait Helper 12-12\nenum Color 13-13"
    );
}

#[test]
fn swift() {
    assert_eq!(
        outline_of("kinds.swift"),
        "let limit 1-1\nvar count 2-2\nclass Shape 4-7\n  func area 6-6\nstruct Point 8-8\nenum Color 9-9\nactor Store 10-10\n\
         extension Shape 11-11\nprotocol Named 12-12\n  func name 12-12\ntypealias Alias 13-13\nfunc plain 15-17"
    );
}

#[test]
fn shell() {
    assert_eq!(outline_of("kinds.sh"), "variable LIMIT 1-1\nexport OUT 2-2\nreadonly FIXED 3-3\nfunction plain 5-8");
}
