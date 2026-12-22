//! The phones subscribed to push notifications.

use super::*;

/// A phone that turned on notifications, as the Pair phone dialog lists it: no endpoint or keys.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PushPhone {
    pub id: i64,
    pub label: String,
    pub added_at: String,
}

/// Adds a subscription, or replaces the one with the same endpoint, and any other the same `device` made.
pub fn add_push_subscription(
    conn: &Connection,
    endpoint: &str,
    p256dh: &str,
    auth: &str,
    label: &str,
    device: Option<&str>,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    if let Some(d) = device {
        tx.execute("DELETE FROM push_subscriptions WHERE device = ?1", [d])
            .map_err(err)?;
    }
    tx.execute(
        &format!("INSERT OR REPLACE INTO push_subscriptions (endpoint, p256dh, auth, label, added_at, device) VALUES (?1, ?2, ?3, ?4, {NOW}, ?5)"),
        params![endpoint, p256dh, auth, label, device],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

pub fn has_push_subscription(conn: &Connection, endpoint: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT 1 FROM push_subscriptions WHERE endpoint = ?1",
        [endpoint],
        |_| Ok(()),
    )
    .optional()
    .map(|r| r.is_some())
    .map_err(err)
}

/// Every subscription as (endpoint, p256dh, auth, label), for sending.
pub fn push_subscriptions(
    conn: &Connection,
) -> Result<Vec<(String, String, String, String)>, String> {
    let mut stmt = conn
        .prepare("SELECT endpoint, p256dh, auth, label FROM push_subscriptions")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Oldest first.
pub fn push_phones(conn: &Connection) -> Result<Vec<PushPhone>, String> {
    let mut stmt = conn
        .prepare("SELECT rowid, label, added_at FROM push_subscriptions ORDER BY rowid")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PushPhone {
                id: r.get(0)?,
                label: r.get(1)?,
                added_at: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn remove_push_subscription(conn: &Connection, endpoint: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM push_subscriptions WHERE endpoint = ?1",
        [endpoint],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_push_phone(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM push_subscriptions WHERE rowid = ?1", [id])
        .map(drop)
        .map_err(err)
}

pub fn clear_push_subscriptions(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM push_subscriptions", [])
        .map(drop)
        .map_err(err)
}
