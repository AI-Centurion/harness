use super::*;

#[test]
fn parse_diff_numbers_the_lines_of_each_hunk() {
    let text = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -3,3 +3,3 @@ fn a() {\n keep\n-old\n+new\n\\ No newline at end of file\n@@ -20 +20,2 @@\n x\n+y\n";
    let files = super::parse_diff(text);
    assert_eq!(files.len(), 1);
    let f = &files[0];
    assert_eq!(
        (
            f.path.as_str(),
            f.from.as_str(),
            f.status,
            f.binary,
            f.add,
            f.del,
            f.left
        ),
        ("src/a.rs", "src/a.rs", "", false, 2, 1, 0)
    );
    assert_eq!(
        f.lines,
        [
            line("hunk", "@@ -3,3 +3,3 @@ fn a() {", None, None),
            line("ctx", " keep", Some(3), Some(3)),
            line("del", "-old", Some(4), None),
            line("add", "+new", None, Some(4)),
            line("hunk", "@@ -20 +20,2 @@", None, None),
            line("ctx", " x", Some(20), Some(20)),
            line("add", "+y", None, Some(21)),
        ]
    );
}

#[test]
fn parse_diff_reads_added_deleted_renamed_and_binary_files() {
    let text = "diff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n\
diff --git a/gone.txt b/gone.txt\ndeleted file mode 100644\n--- a/gone.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n\
diff --git a/old name.rs b/new name.rs\nsimilarity index 90%\nrename from old name.rs\nrename to new name.rs\n\
diff --git a/logo.png b/logo.png\nindex 1..2 100644\nBinary files a/logo.png and b/logo.png differ\n\
diff --git a/raw.bin b/raw.bin\nGIT binary patch\n";
    let files = super::parse_diff(text);
    let summary: Vec<_> = files
        .iter()
        .map(|f| {
            (
                f.path.as_str(),
                f.from.as_str(),
                f.status,
                f.binary,
                f.add,
                f.del,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("new.txt", "new.txt", "added", false, 1, 0),
            ("gone.txt", "gone.txt", "deleted", false, 0, 1),
            ("new name.rs", "old name.rs", "renamed", false, 0, 0),
            ("logo.png", "logo.png", "", true, 0, 0),
            ("raw.bin", "raw.bin", "", true, 0, 0),
        ]
    );
    assert_eq!(files[0].lines[1], line("add", "+hi", None, Some(1)));
    assert_eq!(files[1].lines[1], line("del", "-bye", Some(1), None));
}

#[test]
fn parse_diff_ignores_text_before_the_first_file_and_keeps_an_odd_header_whole() {
    let files = super::parse_diff("junk\n+not a line\ndiff --git odd\n");
    assert_eq!(files.len(), 1);
    assert_eq!(
        (files[0].path.as_str(), files[0].from.as_str()),
        ("diff --git odd", "diff --git odd")
    );
    assert!(files[0].lines.is_empty());
}

#[test]
fn parse_diff_reads_header_lines_inside_a_hunk_as_lines_and_starts_each_file_in_its_header() {
    let files = super::parse_diff(
        "diff --git a/a b/a\n@@ -1 +1 @@\n-new file\ndiff --git a/b b/b\nnew file mode 1\n",
    );
    assert_eq!((files[0].status, files[0].del), ("", 1));
    assert_eq!(files[0].lines[1], line("del", "-new file", Some(1), None));
    assert_eq!((files[1].status, files[1].lines.len()), ("added", 0));
}

#[test]
fn parse_diff_counts_a_bad_hunk_header_from_zero() {
    let f = &super::parse_diff("diff --git a/a b/a\n@@ -x +y @@\n+z\n")[0];
    assert_eq!(f.lines[1], line("add", "+z", None, Some(0)));
}

#[test]
fn parse_diff_caps_lines_per_file_and_in_all() {
    let file = |name: &str, n: usize| {
        format!(
            "diff --git a/{name} b/{name}\n@@ -1 +1,{n} @@\n{}",
            "+x\n".repeat(n)
        )
    };
    // 7 files of 600 lines: each draws 500 (plus its hunk line) until 3000 are drawn in all.
    let text: String = (0..7).map(|i| file(&format!("f{i}"), 600)).collect();
    let files = super::parse_diff(&text);
    let drawn: Vec<_> = files
        .iter()
        .map(|f| (f.lines.len(), f.left, f.add))
        .collect();
    assert_eq!(
        drawn,
        [
            (500, 101, 600),
            (500, 101, 600),
            (500, 101, 600),
            (500, 101, 600),
            (500, 101, 600),
            (500, 101, 600),
            (0, 601, 600)
        ]
    );
    let total: usize = files.iter().map(|f| f.lines.len()).sum();
    assert_eq!(total, super::TOTAL_LINES);
}

#[test]
fn parse_diff_serializes_as_the_front_end_reads_it() {
    let v = super::files_value("diff --git a/a b/a\n@@ -1 +1 @@\n-p\n+q\n");
    assert_eq!(
        v,
        serde_json::json!([{ "path": "a", "from": "a", "status": "", "binary": false, "add": 1, "del": 1, "left": 0, "lines": [
            { "kind": "hunk", "text": "@@ -1 +1 @@" },
            { "kind": "del", "text": "-p", "old": 1 },
            { "kind": "add", "text": "+q", "new": 1 },
        ] }])
    );
}

#[test]
fn parse_diff_whole_draws_every_line_of_a_file_past_the_caps() {
    let text = format!(
        "diff --git a/f b/f\n@@ -1 +1,600 @@\n{}",
        "+x\n".repeat(600)
    );
    let f = &super::parse_diff_whole(&text)[0];
    assert_eq!((f.lines.len(), f.left, f.add), (601, 0, 600));
    assert_eq!(super::parse_diff(&text)[0].left, 101);
}
