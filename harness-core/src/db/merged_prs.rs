//! The pull requests merged into each GitHub repository, copied from GitHub by merged_sync.rs, for the pull request
//! and lines charts of the global metrics. Repositories are `owner/name`, compared in lower case.

use super::*;
use crate::git::MergedChange;

/// How far back the first sync of a repository reads.
const IMPORT_DAYS: i64 = 365;

/// The UTC days the next sync of `repo` reads: from the day before the last one read (GitHub's search can list a
/// pull request a little after it merged), or `IMPORT_DAYS` back for a repository never read, to today.
pub fn merged_sync_days(conn: &Connection, repo: &str) -> Result<Vec<String>, String> {
    let from: String = conn
        .query_row(
            "SELECT COALESCE((SELECT date(synced_day, '-1 day') FROM merged_pr_syncs WHERE repo = lower(?1) AND synced_day IS NOT NULL),
                             date('now', ?2 || ' days'))",
            params![repo, -IMPORT_DAYS],
            |r| r.get(0),
        )
        .map_err(err)?;
    let today: String = conn
        .query_row("SELECT date('now')", [], |r| r.get(0))
        .map_err(err)?;
    days_between(conn, &from, &today)
}

/// Saves `changes`, the pull requests merged into `repo` on the days up to `last_day`, and notes the sync's success.
pub fn record_merged_prs(
    conn: &Connection,
    repo: &str,
    changes: &[MergedChange],
    last_day: &str,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    for c in changes {
        tx.execute("INSERT OR REPLACE INTO merged_prs (url, repo, merged_at, lines) VALUES (?1, lower(?2), ?3, ?4)", params![c.url, repo, c.merged_at, c.lines])
            .map_err(err)?;
    }
    tx.execute(
        "INSERT INTO merged_pr_syncs (repo, synced_day, error) VALUES (lower(?1), ?2, NULL)
         ON CONFLICT (repo) DO UPDATE SET synced_day = excluded.synced_day, error = NULL",
        params![repo, last_day],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

/// Notes that the last sync of `repo` failed with `error`, keeping the day it had read up to.
pub fn record_merged_sync_error(conn: &Connection, repo: &str, error: &str) -> Result<(), String> {
    conn.execute("INSERT INTO merged_pr_syncs (repo, error) VALUES (lower(?1), ?2) ON CONFLICT (repo) DO UPDATE SET error = excluded.error", params![repo, error])
        .map(|_| ())
        .map_err(err)
}

/// One UTC day's merged pull requests in some repositories: how many, and their lines.
#[derive(Debug, PartialEq)]
pub struct MergedDay {
    pub day: String,
    pub prs: i64,
    pub lines: i64,
}

/// The pull requests merged into `repos` by UTC day, every day that had any, oldest first.
pub fn merged_per_day(conn: &Connection, repos: &[String]) -> Result<Vec<MergedDay>, String> {
    let mut stmt = conn
        .prepare("SELECT date(merged_at), COUNT(*), SUM(lines) FROM merged_prs WHERE repo IN (SELECT lower(value) FROM json_each(?1)) GROUP BY 1 ORDER BY 1")
        .map_err(err)?;
    let list = serde_json::to_string(repos).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([list], |r| {
            Ok(MergedDay {
                day: r.get(0)?,
                prs: r.get(1)?,
                lines: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Where the sync of each of `repos` stands: never succeeded (`synced_day` None), and the last sync's error if it failed.
#[derive(Debug, PartialEq)]
pub struct MergedSync {
    pub repo: String,
    pub synced_day: Option<String>,
    pub error: Option<String>,
}

/// The sync state of each of `repos`, in the order given; one never tried has neither a day nor an error.
pub fn merged_syncs(conn: &Connection, repos: &[String]) -> Result<Vec<MergedSync>, String> {
    let mut stmt = conn
        .prepare("SELECT synced_day, error FROM merged_pr_syncs WHERE repo = lower(?1)")
        .map_err(err)?;
    repos
        .iter()
        .map(|repo| {
            let found = stmt
                .query_row([repo], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()
                .map_err(err)?;
            let (synced_day, error) = found.unwrap_or((None, None));
            Ok(MergedSync {
                repo: repo.clone(),
                synced_day,
                error,
            })
        })
        .collect()
}
