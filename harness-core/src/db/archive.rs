//! Archiving queue items and reading the archive.

use super::*;

/// Archives an item: it leaves the queue but keeps its row, with the time, `deleted` (the user discarded it), and
/// the project's quality mode. Item numbers are therefore never reused. Does nothing to an item already archived. The
/// tickets nested under it are nested under nothing from then on.
pub fn archive_queue_item(conn: &Connection, id: i64, deleted: bool) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET archived_at = {NOW}, deleted = ?2, agent_number = NULL, updated_at = {NOW},
                mode = CASE WHEN (SELECT value FROM settings WHERE key = 'project_production:' || project_id) = '1'
                    THEN 'production' ELSE 'prototype' END
             WHERE id = ?1 AND archived_at IS NULL"
        ),
        params![id, deleted],
    )
    .map_err(err)?;
    unnest_bundle(conn, id)
}

/// An archived item with the times worked out from its events.
#[derive(Serialize)]
pub struct Archived {
    #[serde(flatten)]
    pub item: QueueItem,
    pub times: Times,
    /// On a group's first item: how many items the group spawned, by spawn type (`before_pr`, `follow_up`).
    pub spawned: std::collections::BTreeMap<String, i64>,
    pub usage: ItemUsage,
    /// `times` and `usage` as the archive shows them (`times_line`, `usage_line`).
    pub times_line: String,
    pub usage_line: String,
    /// On a group's first item: the lines for the group's items in this list added together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_times_line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_usage_line: Option<String>,
}

/// Which of a project's archived items `archived_queue_items` returns: `limit` of them from `offset`, newest first,
/// only those whose title contains `search` ignoring case, and with `until_id` at least every item down to that one.
pub struct ArchivePage<'a> {
    pub offset: usize,
    pub limit: usize,
    pub search: Option<&'a str>,
    pub until_id: Option<i64>,
}

impl ArchivePage<'_> {
    /// Every archived item.
    pub const ALL: ArchivePage<'static> = ArchivePage {
        offset: 0,
        limit: usize::MAX,
        search: None,
        until_id: None,
    };
}

/// An item's title as the queue shows it (`itemTitle` in util.tsx): its description, else its text's first line.
pub fn item_title<'a>(description: Option<&'a str>, text: &'a str) -> &'a str {
    [
        description.unwrap_or_default(),
        text.split('\n').next().unwrap_or_default(),
    ]
    .into_iter()
    .find(|t| !t.is_empty())
    .unwrap_or("Images only")
}

/// A project's archived items and conversations, newest first; discarded ones only with `deleted`; the ones `page` picks.
/// The search runs in Rust, not SQL: SQLite's `lower` folds only ASCII letters, and `LIKE` reads `%` and `_` as wildcards.
/// With a page, a group's lines (`add_group_lines`) add up only the group's items on that page.
pub fn archived_queue_items(
    conn: &Connection,
    project: &str,
    deleted: bool,
    page: &ArchivePage,
) -> Result<Vec<Archived>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, description, text FROM queue_items WHERE project_id = ?1 AND archived_at IS NOT NULL AND (?2 OR deleted = 0)
             ORDER BY archived_at DESC, id DESC",
        )
        .map_err(err)?;
    let search = page.search.filter(|s| !s.is_empty()).map(str::to_lowercase);
    let ids: Vec<i64> = stmt
        .query_map(params![project, deleted], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?
        .into_iter()
        .filter(|(_, d, t)| {
            search.as_ref().is_none_or(|s| {
                item_title(d.as_deref(), t)
                    .to_lowercase()
                    .contains(s.as_str())
            })
        })
        .map(|(id, ..)| id)
        .collect();
    let until = page
        .until_id
        .and_then(|u| ids.iter().position(|&id| id == u))
        .map_or(0, |n| (n + 1).saturating_sub(page.offset));
    let mut row = conn
        .prepare(&format!(
            "SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1"
        ))
        .map_err(err)?;
    let items: Vec<QueueItem> = ids
        .iter()
        .skip(page.offset)
        .take(page.limit.max(until))
        .map(|&id| row.query_row([id], to_queue_item).map_err(err))
        .collect::<Result<_, _>>()?;
    let mut events = conn
        .prepare(
            "SELECT kind, detail, unixepoch(at, 'subsec'),
                CASE WHEN kind = 'checks_run' THEN unixepoch(json_extract(detail, '$.started')) END,
                CASE WHEN kind = 'checks_run' THEN unixepoch(json_extract(detail, '$.finished')) END
             FROM queue_events WHERE item_id = ?1 ORDER BY at, rowid",
        )
        .map_err(err)?;
    let now: f64 = conn
        .query_row("SELECT unixepoch('now', 'subsec')", [], |r| r.get(0))
        .map_err(err)?;
    let counts = spawn_counts(conn, project)?;
    let mut list = items
        .into_iter()
        .map(|item| {
            let list: Vec<Event> = events
                .query_map([item.id], |r| {
                    Ok(Event {
                        kind: r.get(0)?,
                        detail: r.get(1)?,
                        at: r.get(2)?,
                        started: r.get(3)?,
                        finished: r.get(4)?,
                    })
                })
                .map_err(err)?
                .collect::<Result<_, _>>()
                .map_err(err)?;
            let spawned = counts
                .iter()
                .filter(|(g, ..)| Some(*g) == item.group_id && *g == item.id)
                .map(|(_, t, n)| (t.clone(), *n))
                .collect();
            let (times, usage) = (times(&list, now), item_usage(conn, item.id)?);
            let (times_line, usage_line) = (times_line(&times), usage_line(&usage));
            Ok(Archived {
                times,
                spawned,
                usage,
                times_line,
                usage_line,
                group_times_line: None,
                group_usage_line: None,
                item,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    add_group_lines(&mut list);
    Ok(list)
}

/// Gives each group's first item (lowest id, as the archive lists it) the lines for the group's items added together.
pub(super) fn add_group_lines(list: &mut [Archived]) {
    let key = |a: &Archived| a.item.group_id.unwrap_or(a.item.id);
    let mut groups: std::collections::BTreeMap<i64, Vec<usize>> = std::collections::BTreeMap::new();
    for (n, a) in list.iter().enumerate() {
        groups.entry(key(a)).or_default().push(n);
    }
    for mut g in groups.into_values().filter(|g| g.len() > 1) {
        g.sort_by_key(|&n| list[n].item.id);
        let times = sum_times(g.iter().map(|&n| &list[n].times));
        let usage = sum_usage(g.iter().map(|&n| &list[n].usage));
        let head = &mut list[g[0]];
        head.group_times_line = Some(times_line(&times));
        head.group_usage_line = Some(usage_line(&usage));
    }
}
