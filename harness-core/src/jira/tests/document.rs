use serde_json::{json, Value};

use crate::jira::{document::markdown, document_from_text::document};

fn text(s: &str) -> Value {
    json!({ "type": "text", "text": s })
}
fn marked(s: &str, marks: Value) -> Value {
    json!({ "type": "text", "text": s, "marks": marks })
}
fn node(kind: &str, content: Vec<Value>) -> Value {
    json!({ "type": kind, "content": content })
}
fn read(blocks: Vec<Value>) -> String {
    markdown(&node("doc", blocks))
}

#[test]
fn a_missing_document_is_empty() {
    assert_eq!(markdown(&Value::Null), "");
}

#[test]
fn text_keeps_its_marks_and_links() {
    let link = json!([{ "type": "link", "attrs": { "href": "https://a.test/x(1)" } }]);
    let line = node(
        "paragraph",
        vec![
            marked("bold ", json!([{ "type": "strong" }])),
            marked("x_y", json!([{ "type": "code" }])),
            text(" "),
            marked("here", link),
            json!({ "type": "hardBreak" }),
            json!({ "type": "mention", "attrs": { "text": "@Ada" } }),
            marked(
                "run",
                json!([{ "type": "link", "attrs": { "href": "javascript:alert(1)" } }]),
            ),
        ],
    );
    assert_eq!(
        read(vec![line]),
        "**bold** `x_y` [here](https://a.test/x%281%29)  \n@Adarun"
    );
}

#[test]
fn text_that_looks_like_formatting_stays_text() {
    assert_eq!(
        read(vec![node(
            "paragraph",
            vec![text("2 * 3 < 7, snake_case, _x_, <img>")]
        )]),
        "2 \\* 3 < 7, snake_case, \\_x\\_, \\<img>"
    );
}

#[test]
fn lists_nest() {
    let item = |s: &str, more: Vec<Value>| {
        node(
            "listItem",
            [vec![node("paragraph", vec![text(s)])], more].concat(),
        )
    };
    let inner = node(
        "orderedList",
        vec![item("one", vec![]), item("two", vec![])],
    );
    assert_eq!(
        read(vec![node(
            "bulletList",
            vec![item("a", vec![inner]), item("b", vec![])]
        )]),
        "- a\n  1. one\n  2. two\n- b"
    );
    let task =
        json!({ "type": "taskItem", "attrs": { "state": "DONE" }, "content": [text("ship")] });
    assert_eq!(read(vec![node("taskList", vec![task])]), "- [x] ship");
}

#[test]
fn blocks_are_separated_by_a_blank_line() {
    let heading = json!({ "type": "heading", "attrs": { "level": 2 }, "content": [text("Steps")] });
    let code =
        json!({ "type": "codeBlock", "attrs": { "language": "sh" }, "content": [text("a *b*")] });
    let quote = node(
        "blockquote",
        vec![
            node("paragraph", vec![text("q")]),
            node("paragraph", vec![text("r")]),
        ],
    );
    let media = node(
        "mediaSingle",
        vec![json!({ "type": "media", "attrs": { "alt": "shot.png" } })],
    );
    let date = node(
        "paragraph",
        vec![json!({ "type": "date", "attrs": { "timestamp": "1767225600000" } })],
    );
    assert_eq!(
        read(vec![heading, code, quote, node("rule", vec![]), media, date]),
        "## Steps\n\n```sh\na *b*\n```\n\n> q\n>\n> r\n\n---\n\n[Attachment: shot.png]\n\n2026-01-01"
    );
}

#[test]
fn a_table_keeps_its_cells_on_one_line() {
    let cell = |kind: &str, s: &str| node(kind, vec![node("paragraph", vec![text(s)])]);
    let rows = vec![
        node(
            "tableRow",
            vec![cell("tableHeader", "A"), cell("tableHeader", "B")],
        ),
        node(
            "tableRow",
            vec![cell("tableCell", "x|y"), cell("tableCell", "z")],
        ),
    ];
    assert_eq!(
        read(vec![node("table", rows)]),
        "| A | B |\n| --- | --- |\n| x\\|y | z |"
    );
}

#[test]
fn a_typed_comment_keeps_its_paragraphs_lines_and_links() {
    let link = json!([{ "type": "link", "attrs": { "href": "https://a.test/b" } }]);
    assert_eq!(
        document("One\ntwo (https://a.test/b).\n\n\nThree\n"),
        json!({ "type": "doc", "version": 1, "content": [
            node("paragraph", vec![text("One"), json!({ "type": "hardBreak" }), text("two ("), marked("https://a.test/b", link), text(").")]),
            node("paragraph", vec![text("Three")]),
        ] })
    );
}
