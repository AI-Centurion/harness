//! Listing queues, archived items, metrics and tool counts.

use super::*;

/// The project's queue in order (see queue.rs).
#[tauri::command]
pub(crate) async fn list_queue(app: AppHandle, project: String) -> Result<Vec<db::QueueItem>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::list(&app, &project)).await.map_err(|e| e.to_string())?
}

/// `limit` of the project's archived items and conversations from `offset`, newest first; discarded ones too with
/// `deleted`; only those whose title contains `search`, ignoring case; with `until_id`, at least down to that item.
#[tauri::command(async)]
pub(crate) fn list_archived_queue(db: State<Db>, project: String, deleted: bool, offset: u32, limit: u32, search: Option<String>, until_id: Option<i64>) -> Result<Vec<db::Archived>, String> {
    let page = db::ArchivePage { offset: offset as usize, limit: limit as usize, search: search.as_deref(), until_id };
    with_db(&db, |c| db::archived_queue_items(c, &project, deleted, &page))
}

/// The project's archived items in figures, narrowed by `filters` (`db::project_metrics`).
#[tauri::command(async)]
pub(crate) fn project_metrics(db: State<Db>, project: String, filters: db::MetricFilters) -> Result<db::Metrics, String> {
    with_db(&db, |c| db::project_metrics(c, &project, &filters))
}

/// How many items were finished in each local hour of today across all projects, for the hands-on time chart
/// (`db::finished_per_hour_today`).
#[tauri::command(async)]
pub(crate) fn tickets_closed_today(db: State<Db>) -> Result<[i64; 24], String> {
    with_db(&db, db::finished_per_hour_today)
}

/// Work by day in project `project`, or in every project, for the global metrics pane: pull requests merged and their
/// lines from GitHub, items finished, and prompt sizes (`harness_core::global_metrics`). GitHub is asked with the
/// database let go.
#[tauri::command]
pub(crate) async fn global_metrics(app: AppHandle, project: Option<String>) -> Result<harness_core::global_metrics::GlobalMetrics, String> {
    use harness_core::global_metrics::{by_day, merged_in, recorded, GlobalMetrics};
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        let r = with_db(&db, |c| recorded(c, project.as_deref()))?;
        let (merged, unread) = merged_in(&r.folders, git::merged_changes);
        let days = with_db(&db, |c| by_day(&r, &merged, |a, b| db::days_between(c, a, b)))?;
        Ok(GlobalMetrics { days, unread })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The archived items behind one figure of `project_metrics` (`db::metric_items`).
#[tauri::command(async)]
pub(crate) fn metric_items(db: State<Db>, project: String, filters: db::MetricFilters, figure: String) -> Result<Vec<db::Archived>, String> {
    with_db(&db, |c| db::metric_items(c, &project, &filters, &figure))
}

/// The project's archived items' tool calls by tool, narrowed by mode, model and archive dates (`db::tool_counts`).
#[tauri::command(async)]
pub(crate) fn queue_tool_counts(db: State<Db>, project: String, mode: Option<String>, model: Option<String>, from: Option<String>, to: Option<String>) -> Result<Vec<db::ToolCount>, String> {
    with_db(&db, |c| db::tool_counts(c, &project, mode.as_deref(), model.as_deref(), from.as_deref(), to.as_deref()))
}

/// Every project's queue items and conversations; the page takes its workers from them and marks the unseen ones blue.
#[tauri::command]
pub(crate) async fn list_all_queue(app: AppHandle) -> Result<Vec<db::QueueItem>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::list_all(&app)).await.map_err(|e| e.to_string())?
}
