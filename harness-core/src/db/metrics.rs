//! A project's metrics over its archived items.

use super::*;

/// What the Metrics pane narrows a project's archive by; each is ignored when None. `from` and `to` are archive dates
/// (`YYYY-MM-DD`, inclusive), `mode` production or prototype, `model` a model one of the item's sessions ran on, and
/// `kind` `items` or `conversations`.
#[derive(Deserialize, Default)]
pub struct MetricFilters {
    pub from: Option<String>,
    pub to: Option<String>,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub kind: Option<String>,
}

/// The archived items the filters keep (`sel`), and of those the ones not discarded (`kept`), which the figures cover.
pub(super) const METRIC_SEL: &str = "WITH sel AS (SELECT i.id, i.deleted, i.kind FROM queue_items i
        WHERE i.project_id = :project AND i.archived_at IS NOT NULL
          AND (:from IS NULL OR date(i.archived_at) >= :from) AND (:to IS NULL OR date(i.archived_at) <= :to)
          AND (:mode IS NULL OR i.mode = :mode)
          AND (:model IS NULL OR EXISTS (SELECT 1 FROM queue_usage u WHERE u.item_id = i.id AND u.model = :model))
          AND (:kind IS NULL OR (i.kind IS 'conversation') = (:kind = 'conversations'))),
    kept AS (SELECT id FROM sel WHERE deleted = 0) ";

/// Runs `sql` after `METRIC_SEL` with the filters bound, and `:arg` when given.
pub(super) fn metric_rows<T>(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
    sql: &str,
    arg: Option<&str>,
    map: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>, String> {
    let mut stmt = conn.prepare(&format!("{METRIC_SEL}{sql}")).map_err(err)?;
    let mut p: Vec<(&str, &dyn rusqlite::ToSql)> = vec![
        (":project", &project),
        (":from", &f.from),
        (":to", &f.to),
        (":mode", &f.mode),
        (":model", &f.model),
        (":kind", &f.kind),
    ];
    if let Some(a) = &arg {
        p.push((":arg", a));
    }
    let rows = stmt
        .query_map(p.as_slice(), map)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    rows
}

/// One model's tokens over the figures' items.
#[derive(Serialize, Debug, PartialEq)]
pub struct ModelTokens {
    pub model: String,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
}

/// A user action on the items, by kind: how many times, and on how many items.
#[derive(Serialize, Debug, PartialEq)]
pub struct TouchCount {
    pub kind: String,
    pub count: i64,
    pub items: i64,
}

/// A project's archive in figures (`project_metrics`). Every figure but `discarded` covers the `items` items and
/// conversations kept by the filters and not discarded; averages are a figure over `items`.
#[derive(Serialize, Default, Debug)]
pub struct Metrics {
    pub items: i64,
    pub finished: i64,
    pub discarded: i64,
    pub conversations: i64,
    /// Seconds summed over the items, by figure (`time_figures`).
    pub times: std::collections::BTreeMap<String, f64>,
    /// Each figure of `times` as the Times chart shows it: the sum, and the sum over `items`.
    pub time_texts: std::collections::BTreeMap<String, String>,
    pub touches: Vec<TouchCount>,
    pub tokens: Vec<ModelTokens>,
    pub tools: Vec<ToolCount>,
    /// Items spawned, by spawn type (`before_pr`, `follow_up`).
    pub spawned: std::collections::BTreeMap<String, i64>,
    /// Every model the project's archived sessions ran on, for the model filter.
    pub models: Vec<String>,
    /// The figures by archive day, every day from the first to the last.
    pub daily: Vec<DayFigures>,
}

/// One archive day (`YYYY-MM-DD`, UTC): items finished, and their average seconds through the queue and in GitHub Actions.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct DayFigures {
    pub day: String,
    pub finished: i64,
    pub queued: f64,
    pub checks: f64,
    /// `queued` and `checks` as the charts show them.
    pub queued_text: String,
    pub checks_text: String,
}

/// The archive day (`YYYY-MM-DD`) of an item, from `archived_at` as `NOW` writes it.
pub(super) fn archive_day(a: &Archived) -> &str {
    a.item
        .archived_at
        .as_deref()
        .map_or("", |t| t.get(..10).unwrap_or(t))
}

/// `kept`'s finished items by archive day, with the days between that have none as zeros.
pub(super) fn daily_figures(
    conn: &Connection,
    kept: &[Archived],
) -> Result<Vec<DayFigures>, String> {
    let mut days: std::collections::BTreeMap<String, DayFigures> =
        std::collections::BTreeMap::new();
    for a in kept
        .iter()
        .filter(|a| a.item.kind.as_deref() != Some("conversation"))
    {
        let d = days.entry(archive_day(a).into()).or_default();
        d.finished += 1;
        d.queued += a.times.queued;
        d.checks += a.times.checks;
    }
    let (Some(first), Some(last)) = (
        days.keys().next().cloned(),
        days.keys().next_back().cloned(),
    ) else {
        return Ok(vec![]);
    };
    Ok(days_between(conn, &first, &last)?
        .into_iter()
        .map(|day| {
            let d = days.remove(&day).unwrap_or_default();
            let avg = |sum: f64| {
                if d.finished > 0 {
                    sum / d.finished as f64
                } else {
                    0.0
                }
            };
            let (queued, checks) = (avg(d.queued), avg(d.checks));
            DayFigures {
                queued_text: span(queued),
                checks_text: span(checks),
                queued,
                checks,
                finished: d.finished,
                day,
            }
        })
        .collect())
}

/// Every day (`YYYY-MM-DD`) from `first` to `last`, both included.
pub fn days_between(conn: &Connection, first: &str, last: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("WITH RECURSIVE d(day) AS (SELECT ?1 UNION ALL SELECT date(day, '+1 day') FROM d WHERE day < ?2) SELECT day FROM d").map_err(err)?;
    let all = stmt
        .query_map([first, last], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    all
}

/// An archived item's times by figure: through the queue, working, total, agent, waiting for the user, questions
/// answered, GitHub Actions, resolving conflicts.
pub(super) fn time_figures(a: &Archived) -> [(&'static str, f64); 8] {
    let t = &a.times;
    let v = [
        t.queued,
        t.working,
        t.total,
        a.usage.agent_secs,
        t.waiting,
        t.questions.iter().sum(),
        t.checks,
        t.conflict,
    ];
    std::array::from_fn(|n| (TIME_FIGURES[n], v[n]))
}

pub(super) const TIME_FIGURES: [&str; 8] = [
    "queued",
    "working",
    "total",
    "agent",
    "waiting",
    "questions",
    "checks",
    "conflict",
];

/// The archived items the filters keep and not discarded, with their times.
pub(super) fn kept_items(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
) -> Result<Vec<Archived>, String> {
    let ids: std::collections::HashSet<i64> =
        metric_rows(conn, project, f, "SELECT id FROM kept", None, |r| r.get(0))?
            .into_iter()
            .collect();
    Ok(
        archived_queue_items(conn, project, false, &ArchivePage::ALL)?
            .into_iter()
            .filter(|a| ids.contains(&a.item.id))
            .collect(),
    )
}

/// The project's archived items in figures, narrowed by `f`. Times come from each item's events (`times`), which SQL
/// cannot add up; the rest is counted in SQL.
pub fn project_metrics(
    conn: &Connection,
    project: &str,
    f: &MetricFilters,
) -> Result<Metrics, String> {
    let mut m = Metrics::default();
    let kept = kept_items(conn, project, f)?;
    m.items = kept.len() as i64;
    for a in &kept {
        for (k, v) in time_figures(a) {
            *m.times.entry(k.into()).or_default() += v;
        }
    }
    for k in TIME_FIGURES {
        let t = m.times.get(k).copied().unwrap_or_default();
        let per = if m.items > 0 { t / m.items as f64 } else { 0.0 };
        m.time_texts
            .insert(k.into(), format!("{} · {} per item", span(t), span(per)));
    }
    m.daily = daily_figures(conn, &kept)?;
    (m.finished, m.discarded, m.conversations) = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(SUM(deleted = 0 AND kind IS NOT 'conversation'), 0), COALESCE(SUM(deleted = 1), 0),
            COALESCE(SUM(deleted = 0 AND kind IS 'conversation'), 0) FROM sel",
        None,
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?[0];
    m.touches = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(detail, ''), COUNT(*), COUNT(DISTINCT item_id) FROM queue_events JOIN kept ON kept.id = item_id
         WHERE kind = 'action' GROUP BY detail ORDER BY COUNT(*) DESC, detail",
        None,
        |r| Ok(TouchCount { kind: r.get(0)?, count: r.get(1)?, items: r.get(2)? }),
    )?;
    m.tokens = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(model, ''), SUM(input), SUM(output), SUM(cache_read), SUM(cache_write) FROM queue_usage JOIN kept ON kept.id = item_id
         WHERE :model IS NULL OR model = :model GROUP BY model ORDER BY SUM(output) DESC, model",
        None,
        |r| Ok(ModelTokens { model: r.get(0)?, input: r.get(1)?, output: r.get(2)?, cache_read: r.get(3)?, cache_write: r.get(4)? }),
    )?;
    m.tools = metric_rows(
        conn,
        project,
        f,
        "SELECT t.tool, t.program, SUM(t.calls), COUNT(DISTINCT t.item_id) FROM queue_tool_calls t JOIN kept ON kept.id = t.item_id
         LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
         WHERE :model IS NULL OR u.model = :model
         GROUP BY t.tool, t.program ORDER BY SUM(t.calls) DESC, t.tool, t.program",
        None,
        |r| Ok(ToolCount { tool: r.get(0)?, program: r.get(1)?, calls: r.get(2)?, items: r.get(3)? }),
    )?;
    m.spawned = metric_rows(
        conn,
        project,
        f,
        "SELECT spawn_type, COUNT(*) FROM queue_items JOIN kept USING (id) WHERE parent_id IS NOT NULL AND spawn_type IS NOT NULL GROUP BY spawn_type",
        None,
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?
    .into_iter()
    .collect();
    let mut stmt = conn
        .prepare("SELECT DISTINCT u.model FROM queue_usage u JOIN queue_items i ON i.id = u.item_id WHERE i.project_id = ?1 AND i.archived_at IS NOT NULL AND u.model IS NOT NULL ORDER BY u.model")
        .map_err(err)?;
    m.models = stmt
        .query_map([project], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(m)
}
