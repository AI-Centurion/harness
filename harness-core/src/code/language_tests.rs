//! `code def`, `code refs` and `code outline` on small files in the languages beside Rust and TypeScript.

use super::tests::repo_with;
use super::*;

const PYTHON: &str = "\
LIMIT = 3

class Store:
    # Takes n.
    @staticmethod
    def take(n):
        return n + LIMIT
";

const GO: &str = "\
package app

// Store keeps slots.
type Store struct{ n int }

func (s *Store) Take(n int) int { return n }
";

const CPP: &str = "\
#define LIMIT 3
class Store {
    int take(int n);
};

// Takes n.
int app::Store::take(int n) { return n + LIMIT; }
";

const SWIFT: &str = "\
class Store {}
extension Store {
    func more() -> Int { 1 }
}
";

const RUBY: &str = "\
LIMIT = 3

class Store
  def take(n)
    n + LIMIT
  end
end
";

const SHELL: &str = "\
take() {
  echo \"$LIMIT\"
}
# take in a comment
echo 'take'
take
";

fn repo(name: &str) -> std::path::PathBuf {
    let files = [("app.py", PYTHON), ("app.go", GO), ("app.cpp", CPP), ("app.swift", SWIFT), ("app.rb", RUBY), ("app.sh", SHELL)];
    let mut with_vendored = files.to_vec();
    with_vendored.push(("vendor/app.go", GO));
    repo_with(name, &with_vendored)
}

#[test]
fn outline_uses_each_languages_own_words() {
    let dir = repo("languages-outline");
    assert_eq!(outline(&dir, "app.py").unwrap(), "variable LIMIT 1-1\nclass Store 3-7\n  def take 5-7");
    assert_eq!(outline(&dir, "app.go").unwrap(), "type Store 4-4\nfunc Take 6-6");
    assert_eq!(outline(&dir, "app.cpp").unwrap(), "#define LIMIT 1-1\nclass Store 2-4\n  function take 3-3\nfunction app::Store::take 7-7");
    assert_eq!(outline(&dir, "app.swift").unwrap(), "class Store 1-1\nextension Store 2-4\n  func more 3-3");
    assert_eq!(outline(&dir, "app.sh").unwrap(), "function take 1-3");
}

#[test]
fn def_takes_in_decorators_and_the_comments_above_them() {
    let dir = repo("languages-decorators");
    let take = def(&dir, "Store.take").unwrap();
    assert!(take.contains("app.py:4-7\n4      # Takes n.\n5      @staticmethod\n"), "{take}");
}

#[test]
fn def_finds_a_method_by_the_type_it_is_defined_on() {
    let dir = repo("languages-owner");
    assert_eq!(def(&dir, "Store.Take").unwrap(), "app.go:6-6\n6  func (s *Store) Take(n int) int { return n }");
    let cpp = def(&dir, "app::Store::take").unwrap();
    assert!(cpp.starts_with("app.cpp:3-3\n") && cpp.contains("\n\napp.cpp:6-7\n6  // Takes n.\n"), "{cpp}");
    assert!(def(&dir, "Store.more").unwrap().starts_with("app.swift:3-3\n"));
    assert!(def(&dir, "Other.more").is_err());
}

#[test]
fn def_finds_a_go_type_with_its_doc_comment_but_skips_vendored_files() {
    let dir = repo("languages-go-type");
    let store = def(&dir, "Store").unwrap();
    assert!(store.contains("app.go:3-4\n3  // Store keeps slots.\n"), "{store}");
    assert!(!store.contains("vendor"), "{store}");
}

#[test]
fn refs_finds_constants_and_shell_names_but_not_comments_or_strings() {
    let dir = repo("languages-refs");
    assert_eq!(
        refs(&dir, "LIMIT").unwrap(),
        [
            "app.cpp:7  function app::Store::take  int app::Store::take(int n) { return n + LIMIT; }",
            "app.py:7  def take  return n + LIMIT",
            "app.rb:5  def take  n + LIMIT",
            "app.sh:2  function take  echo \"$LIMIT\"",
        ]
        .join("\n")
    );
    assert_eq!(refs(&dir, "take").unwrap(), "app.sh:6  -  take");
}

#[test]
fn the_commands_help_names_every_language() {
    let languages = source::language_names("and");
    for name in ["code def", "code refs", "code outline"] {
        let command = crate::HARNESS_COMMANDS.iter().find(|c| c.name == name).unwrap();
        assert!(command.about.contains(&languages), "{name}: {}", command.about);
    }
}

#[test]
fn def_finds_a_method_on_a_generic_go_type() {
    let dir = repo_with("languages-generic", &[("box.go", "package app\n\nfunc (b Box[T]) Take() T { return b.v }\n")]);
    assert_eq!(def(&dir, "Box.Take").unwrap(), "box.go:3-3\n3  func (b Box[T]) Take() T { return b.v }");
}

#[test]
fn refs_lists_a_line_once_and_reads_php_names() {
    let dir = repo_with("languages-php", &[("app.php", "<?php\nfunction take($n) { return $n; }\necho take(take(1));\n")]);
    assert_eq!(refs(&dir, "take").unwrap(), "app.php:3  -  echo take(take(1));");
    assert_eq!(
        refs(&dir, "missing").unwrap_err(),
        format!("No uses of missing in the {} files under {}.", source::language_names("and"), dir.display())
    );
}

#[test]
fn outline_of_a_file_without_definitions_fails() {
    let dir = repo_with("languages-empty", &[("run.sh", "echo hi\n")]);
    assert_eq!(outline(&dir, "run.sh").unwrap_err(), "run.sh has no definitions.");
}
