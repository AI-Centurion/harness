//! Moving the usage files of earlier versions into the database.

use super::*;

/// Moves each account's usage file (`<account>.json`, timed by when it was last written) and limit-hit file
/// (`<account>.hit`) in the usage folder `dir` into the database, deleting each once saved: run at app start, it finds
/// files only the first time. A reading newer than a file's is kept.
pub fn import_files(conn: &Connection, dir: &Path) -> Result<(), String> {
    for path in std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        let Some(account) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|a| is_account(a))
        else {
            continue;
        };
        match path.extension().and_then(|x| x.to_str()) {
            Some("json") => import_reading(conn, account, &path)?,
            Some("hit") => import_hit(conn, account, &path)?,
            _ => continue,
        }
        std::fs::remove_file(&path)
            .map_err(|e| format!("Could not delete {}: {e}", path.display()))?;
    }
    Ok(())
}

fn import_reading(conn: &Connection, account: &str, path: &Path) -> Result<(), String> {
    let Some(usage) = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return Ok(());
    };
    let written = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let read_at = written
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    record(
        conn,
        account,
        window_of(usage.get("five_hour")),
        window_of(usage.get("seven_day")),
        read_at,
    )
}

fn import_hit(conn: &Connection, account: &str, path: &Path) -> Result<(), String> {
    match std::fs::read_to_string(path)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok())
    {
        Some(until) => crate::db::save_limit_hit(conn, account, until),
        None => Ok(()),
    }
}
