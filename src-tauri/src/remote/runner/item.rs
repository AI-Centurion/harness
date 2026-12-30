//! A worker on a GitHub runner listing and ticking its brief's open boxes (`harness-command item open-boxes|tick`,
//! github-runner/item.js): this Mac runs the same functions as those commands do here (harness-core cli.rs), on the
//! brief of the run's own item only. A number naming another item is refused in the answer; the tunnel stays open.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{json, Value};

use super::*;
use harness_core::cli::{brief_open_boxes, item_number, tick_brief, MAX_TEXT};

/// What the runner sends, and what this Mac answers to either.
const TICK: &str = "item tick";
const OPEN_BOXES: &str = "item open-boxes";
const ANSWERED: &str = "item answered";
const MOST_ID_CHARS: usize = 64;
/// More than any item number takes, written as `T12` or `#12`.
const MOST_NUMBER_CHARS: usize = 24;

/// A request about a brief's boxes, with the item number as the worker wrote it.
#[derive(Debug, PartialEq)]
pub(super) enum BoxRequest {
    Tick { number: String, text: String },
    OpenBoxes { number: String },
}

impl BoxRequest {
    fn number(&self) -> &str {
        match self {
            BoxRequest::Tick { number, .. } | BoxRequest::OpenBoxes { number } => number,
        }
    }
}

/// Does a request on the run's item, and says what came of it: nothing for a tick, the open boxes for a list.
pub(super) type BriefBoxes = Arc<dyn Fn(&BoxRequest) -> Result<String, String> + Send + Sync>;

/// `BriefBoxes` for the agent with handle `handle`, the run's.
pub(super) fn for_run(app: AppHandle, handle: String) -> BriefBoxes {
    Arc::new(move |request| boxes_for_agent(&app, &handle, request))
}

fn boxes_for_agent(app: &AppHandle, handle: &str, request: &BoxRequest) -> Result<String, String> {
    with_db(&app.state::<Db>(), |c| boxes_for_pane(c, handle, &|number| crate::queue::brief_path(app, number), request))
}

/// Does `request` on the brief of the item whose worker runs in pane `handle`, the brief file of item `n` being at
/// `brief_path(n)`.
fn boxes_for_pane(conn: &Connection, handle: &str, brief_path: &dyn Fn(i64) -> Result<PathBuf, String>, request: &BoxRequest) -> Result<String, String> {
    let item = db::pane_item(conn, handle)?.ok_or("This run's worker has no queue item on the Mac.")?;
    let number = own_number(request, item)?;
    let path = brief_path(number)?;
    match request {
        BoxRequest::Tick { text, .. } => tick_brief(conn, &path, number, text).map(|()| String::new()),
        BoxRequest::OpenBoxes { .. } => brief_open_boxes(&path, number),
    }
}

/// The number `request` names, when it is `item`, the run's own.
fn own_number(request: &BoxRequest, item: i64) -> Result<i64, String> {
    let number = item_number(request.number())?;
    if number != item {
        return Err(format!("Item {number} is not the item you work on, which is {item}: on a GitHub runner you list and tick only your own item's boxes, so nothing changed."));
    }
    Ok(number)
}

/// The request's id and what it asks, when `header` is a request about a brief's boxes that this Mac takes.
pub(super) fn read_request(header: &Value) -> Option<(String, BoxRequest)> {
    let id = header["id"].as_str().filter(|id| !id.is_empty() && id.len() <= MOST_ID_CHARS)?;
    Some((id.into(), read_box_request(header)?))
}

/// What `header` asks, when it names an item number short enough and, for a tick, a box of at most `MAX_TEXT`.
fn read_box_request(header: &Value) -> Option<BoxRequest> {
    let number = header["item"].as_str().filter(|number| number.len() <= MOST_NUMBER_CHARS)?.to_string();
    match header["op"].as_str()? {
        TICK => Some(BoxRequest::Tick { number, text: header["box"].as_str().filter(|text| text.len() <= MAX_TEXT)?.into() }),
        OPEN_BOXES => Some(BoxRequest::OpenBoxes { number }),
        _ => None,
    }
}

/// The answer to request `id`: what was said, or why it failed.
pub(super) fn answer(id: &str, done: Result<String, String>) -> Msg {
    let header = match done {
        Ok(said) => json!({ "op": ANSWERED, "id": id, "said": said }),
        Err(failed) => json!({ "op": ANSWERED, "id": id, "failed": failed }),
    };
    Msg::new(header, [])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(number: &str, text: &str) -> BoxRequest {
        BoxRequest::Tick { number: number.into(), text: text.into() }
    }

    #[test]
    fn a_request_is_read_only_with_a_short_id_a_short_number_and_a_box_of_at_most_max_text() {
        let request = |op: &str, id: &str, number: &str, text: &str| read_request(&json!({ "op": op, "id": id, "item": number, "box": text }));
        assert_eq!(request(TICK, "a1", "T12", "Add it"), Some(("a1".into(), tick("T12", "Add it"))));
        assert_eq!(request(OPEN_BOXES, "a1", "#12", ""), Some(("a1".into(), BoxRequest::OpenBoxes { number: "#12".into() })));
        let longest = (&"i".repeat(MOST_ID_CHARS), &"1".repeat(MOST_NUMBER_CHARS), &"b".repeat(MAX_TEXT));
        assert_eq!(request(TICK, longest.0, longest.1, longest.2), Some((longest.0.clone(), tick(longest.1, longest.2))));
        assert_eq!(request(TICK, "", "12", "Add it"), None);
        assert_eq!(request(TICK, &"i".repeat(MOST_ID_CHARS + 1), "12", "Add it"), None);
        assert_eq!(request(TICK, "a1", &"1".repeat(MOST_NUMBER_CHARS + 1), "Add it"), None);
        assert_eq!(request(TICK, "a1", "12", &"b".repeat(MAX_TEXT + 1)), None);
        assert_eq!(request("item untick", "a1", "12", "Add it"), None);
        assert_eq!(read_request(&json!({ "op": TICK, "id": "a1", "item": "12" })), None);
        assert_eq!(read_request(&json!({ "op": OPEN_BOXES, "id": "a1", "item": 12 })), None);
    }

    #[test]
    fn only_the_runs_own_item_is_listed_or_ticked() {
        assert_eq!(own_number(&tick("T12", "Add it"), 12), Ok(12));
        assert_eq!(own_number(&BoxRequest::OpenBoxes { number: "#12".into() }, 12), Ok(12));
        for request in [tick("13", "Add it"), BoxRequest::OpenBoxes { number: "13".into() }] {
            assert!(own_number(&request, 12).unwrap_err().starts_with("Item 13 is not the item you work on, which is 12"));
        }
        assert_eq!(own_number(&tick("x1", "Add it"), 12), Err("x1 is not a queue item number.".into()));
    }

    /// A database whose item has its worker in pane `pane-1`, a folder for briefs holding its brief, and its number.
    fn item_in_pane(label: &str) -> (Connection, PathBuf, i64) {
        let conn = db::open(":memory:").unwrap();
        let project = db::create_project(&conn, "p").unwrap();
        let item = db::add_untriaged_item(&conn, &project.id, "One").unwrap();
        conn.execute("UPDATE queue_items SET worker_pane = 'pane-1' WHERE id = ?1", [item]).unwrap();
        let briefs = std::env::temp_dir().join(format!("harness-runner-item-{label}-{}", std::process::id()));
        std::fs::create_dir_all(&briefs).unwrap();
        std::fs::write(briefs.join(format!("{item}.md")), "- [ ] First box\n- [ ] Second box\n").unwrap();
        (conn, briefs, item)
    }

    #[test]
    fn the_pane_items_boxes_are_listed_and_ticked_in_its_brief_file() {
        let (conn, briefs, item) = item_in_pane("ticks");
        let brief_path = |n: i64| Ok(briefs.join(format!("{n}.md")));
        let list = BoxRequest::OpenBoxes { number: format!("T{item}") };
        assert_eq!(boxes_for_pane(&conn, "pane-1", &brief_path, &list), Ok("First box\nSecond box".into()));
        assert_eq!(boxes_for_pane(&conn, "pane-1", &brief_path, &tick(&item.to_string(), "First box")), Ok(String::new()));
        assert_eq!(std::fs::read_to_string(briefs.join(format!("{item}.md"))).unwrap(), "- [x] First box\n- [ ] Second box\n");
        assert_eq!(boxes_for_pane(&conn, "pane-1", &brief_path, &tick(&item.to_string(), "Third box")), Err("No unticked box matches \"Third box\".".into()));
    }

    #[test]
    fn a_pane_without_an_item_another_items_number_or_no_brief_folder_is_refused() {
        let (conn, briefs, item) = item_in_pane("refused");
        let brief_path = |n: i64| Ok(briefs.join(format!("{n}.md")));
        let list = |number: i64| BoxRequest::OpenBoxes { number: number.to_string() };
        assert_eq!(boxes_for_pane(&conn, "pane-2", &brief_path, &list(item)), Err("This run's worker has no queue item on the Mac.".into()));
        let other = boxes_for_pane(&conn, "pane-1", &brief_path, &list(item + 1)).unwrap_err();
        assert!(other.starts_with(&format!("Item {} is not the item you work on, which is {item}", item + 1)), "{other}");
        let no_folder = |_: i64| Err("No data folder.".to_string());
        assert_eq!(boxes_for_pane(&conn, "pane-1", &no_folder, &list(item)), Err("No data folder.".into()));
        assert!(boxes_for_pane(&Connection::open_in_memory().unwrap(), "pane-1", &brief_path, &list(item)).unwrap_err().contains("queue_items"));
    }

    #[test]
    fn the_answer_gives_what_was_said_or_why_it_failed() {
        assert_eq!(answer("a1", Ok(String::new())).header, json!({ "op": ANSWERED, "id": "a1", "said": "" }));
        assert_eq!(answer("a1", Err("No.".into())).header, json!({ "op": ANSWERED, "id": "a1", "failed": "No." }));
    }
}
