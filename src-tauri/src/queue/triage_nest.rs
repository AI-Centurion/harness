//! Nesting a ticket under another of its project's Todo or Overnight tickets when the triager names one in
//! `nest_under`, so one worker does both on stacked pull requests (db/bundles.rs).

use super::*;

/// The tickets item `item` may be nested under, among the live `items`: its project's Todo and Overnight tickets that
/// are nested under nothing and whose bundle has room, other than itself.
pub(super) fn nest_candidates<'a>(items: &'a [QueueItem], item: &QueueItem) -> Vec<&'a QueueItem> {
    let nested = |lead: i64| items.iter().filter(|i| i.lead_id == Some(lead)).count();
    items
        .iter()
        .filter(|i| i.id != item.id && i.project_id == item.project_id && i.lead_id.is_none())
        .filter(|i| {
            matches!(i.state.as_str(), "queued" | "triaging" | "hold")
                && i.kind.is_none()
                && i.pr_number.is_none()
        })
        .filter(|i| nested(i.id) + 1 < db::BUNDLE_MAX)
        .collect()
}

/// What a triager's message says about `candidates` (`nest_candidates`), which its `nest_under` may name; empty when
/// there are none.
pub(super) fn nest_section(candidates: &[&QueueItem]) -> String {
    if candidates.is_empty() {
        return String::new();
    }
    let mut s = String::from(
        "\nThe project's tickets in Todo and Overnight, which nest_under may name (id: title):\n",
    );
    for i in candidates {
        let title = i
            .description
            .as_deref()
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| i.text.lines().next().unwrap_or_default());
        s.push_str(&format!("- {}: {}\n", i.id, title.trim()));
    }
    s
}

/// The section `nest_section` gives for item `item`, read from the database.
pub(super) fn nest_message(c: &rusqlite::Connection, item: &QueueItem) -> String {
    let items = db::all_queue_items(c).unwrap_or_default();
    nest_section(&nest_candidates(&items, item))
}

/// Nests item `id` under the ticket the triager's output `b` names in `nest_under`. Ignored when it names none, or one
/// no longer in Todo or Overnight or with no room left (`db::nest_item` refuses it).
pub(super) fn triage_nest(c: &rusqlite::Connection, id: i64, b: &Value) {
    if let Some(lead) = b["nest_under"].as_i64() {
        let _ = db::nest_item(c, id, lead);
    }
}
