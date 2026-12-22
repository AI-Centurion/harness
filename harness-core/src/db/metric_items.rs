//! The archived items behind one metric.

use super::*;

/// The archived items behind one figure of `project_metrics`, newest first: `finished`, `discarded`, `conversations`,
/// `time:<figure>` (the items it is not zero for), `day:<YYYY-MM-DD>` (the items finished that day), `touch:<kind>`, `model:<model>`, `tool:<tool>:<program>` or
/// `spawned:<spawn type>`.
pub fn metric_items(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
    figure: &str,
) -> Result<Vec<Archived>, String> {
    let (kind, arg) = figure.split_once(':').unwrap_or((figure, ""));
    match kind {
        "time" => filter_kept_items(conn, project, f, |a| has_time(a, arg)),
        "day" => filter_kept_items(conn, project, f, |a| finished_on(a, arg)),
        _ => {
            let sql = pick_figure_query(kind).ok_or_else(|| format!("No such figure: {figure}"))?;
            load_selected_items(conn, project, f, sql, arg)
        }
    }
}

/// The items `kept_items` gives that `keep` is true for.
pub(super) fn filter_kept_items(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
    keep: impl FnMut(&Archived) -> bool,
) -> Result<Vec<Archived>, String> {
    Ok(kept_items(conn, project, f)?
        .into_iter()
        .filter(keep)
        .collect())
}

/// Whether the item's time `figure` (one of `TIME_FIGURES`) is above zero.
pub(super) fn has_time(a: &Archived, figure: &str) -> bool {
    time_figures(a)
        .iter()
        .any(|(k, v)| *k == figure && *v > 0.0)
}

/// Whether the item finished, as opposed to being a conversation, on archive day `day`.
pub(super) fn finished_on(a: &Archived, day: &str) -> bool {
    a.item.kind.as_deref() != Some("conversation") && archive_day(a) == day
}

/// The query, run after `METRIC_SEL`, that selects the ids behind a figure of kind `kind`; None for an unknown kind.
pub(super) fn pick_figure_query(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "finished" => "SELECT id FROM sel WHERE deleted = 0 AND kind IS NOT 'conversation'",
        "discarded" => "SELECT id FROM sel WHERE deleted = 1",
        "conversations" => "SELECT id FROM sel WHERE deleted = 0 AND kind IS 'conversation'",
        "touch" => "SELECT item_id FROM queue_events JOIN kept ON kept.id = item_id WHERE kind = 'action' AND COALESCE(detail, '') = :arg",
        "model" => "SELECT item_id FROM queue_usage JOIN kept ON kept.id = item_id WHERE COALESCE(model, '') = :arg",
        "tool" => {
            "SELECT t.item_id FROM queue_tool_calls t JOIN kept ON kept.id = t.item_id
             LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
             WHERE t.tool || ':' || t.program = :arg AND (:model IS NULL OR u.model = :model)"
        }
        "spawned" => "SELECT id FROM queue_items JOIN kept USING (id) WHERE spawn_type = :arg",
        _ => return None,
    })
}

/// The archived items, discarded ones too, whose ids `sql` selects; `arg` is bound as `:arg` when `sql` uses it.
pub(super) fn load_selected_items(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
    sql: &str,
    arg: &str,
) -> Result<Vec<Archived>, String> {
    let ids: std::collections::HashSet<i64> = metric_rows(
        conn,
        project,
        f,
        sql,
        sql.contains(":arg").then_some(arg),
        |r| r.get(0),
    )?
    .into_iter()
    .collect();
    Ok(
        archived_queue_items(conn, project, true, &ArchivePage::ALL)?
            .into_iter()
            .filter(|a| ids.contains(&a.item.id))
            .collect(),
    )
}
