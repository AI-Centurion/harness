//! The owner's devices, each known by the public key its browser made when it was paired, and the one-time pairing
//! codes the Pair phone dialog shows.

use super::*;

/// How long a pairing code works after the Pair phone dialog makes it.
pub const PAIRING_CODE_MINUTES: u32 = 10;

/// One of the owner's devices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    /// The device's public key, base64url: what it proves it holds each time it connects.
    pub key: String,
    /// The name its browser gave when it paired or asked.
    pub name: String,
    /// `full`, `read`, `asking` (waiting for the owner's answer) or `refused`.
    pub access: String,
    pub added_at: String,
}

/// Keeps a one-time pairing code for a device given `access` (`full` or `read`). `code` is the code's hash: the code
/// itself is only in the QR code.
pub fn add_pairing_code(c: &Connection, code: &str, access: &str) -> Result<(), String> {
    granted(access)?;
    c.execute(
        &format!("INSERT INTO pairing_codes (code, access, created_at) VALUES (?1, ?2, {NOW})"),
        params![code, access],
    )
    .map(drop)
    .map_err(err)
}

/// Uses up pairing code `code` (a hash, as kept): the access it gives, or None when it is unknown, used or too old.
/// Codes past their time are deleted too.
pub fn take_pairing_code(c: &Connection, code: &str) -> Result<Option<String>, String> {
    let fresh = format!("strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{PAIRING_CODE_MINUTES} minutes')");
    let access = c
        .query_row(
            &format!("SELECT access FROM pairing_codes WHERE code = ?1 AND created_at > {fresh}"),
            [code],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    c.execute(
        &format!("DELETE FROM pairing_codes WHERE code = ?1 OR created_at <= {fresh}"),
        [code],
    )
    .map_err(err)?;
    Ok(access)
}

/// Adds the device with key `key`, or gives it new access and name.
pub fn add_device(c: &Connection, key: &str, name: &str, access: &str) -> Result<(), String> {
    granted(access)?;
    c.execute(
        &format!(
            "INSERT INTO devices (key, name, access, added_at) VALUES (?1, ?2, ?3, {NOW})
             ON CONFLICT (key) DO UPDATE SET name = ?2, access = ?3"
        ),
        params![key, name, access],
    )
    .map(drop)
    .map_err(err)
}

pub fn device(c: &Connection, key: &str) -> Result<Option<Device>, String> {
    c.query_row(
        "SELECT key, name, access, added_at FROM devices WHERE key = ?1",
        [key],
        row,
    )
    .optional()
    .map_err(err)
}

/// Records that the device with key `key` asks for access. True when it had not asked before, so the Mac is told once.
pub fn ask_access(c: &Connection, key: &str, name: &str) -> Result<bool, String> {
    c.execute(&format!("INSERT INTO devices (key, name, access, added_at) VALUES (?1, ?2, 'asking', {NOW}) ON CONFLICT (key) DO NOTHING"), params![key, name])
        .map(|n| n == 1)
        .map_err(err)
}

/// Gives device `key` `full`, `read` or `refused`. An error when it is not known.
pub fn set_device_access(c: &Connection, key: &str, access: &str) -> Result<(), String> {
    if access != "refused" {
        granted(access)?;
    }
    match c
        .execute(
            "UPDATE devices SET access = ?2 WHERE key = ?1",
            params![key, access],
        )
        .map_err(err)?
    {
        0 => Err("That device is not known.".into()),
        _ => Ok(()),
    }
}

/// Forgets device `key`: it has to pair again.
pub fn remove_device(c: &Connection, key: &str) -> Result<(), String> {
    c.execute("DELETE FROM devices WHERE key = ?1", [key])
        .map(drop)
        .map_err(err)
}

/// Newest first.
pub fn devices(c: &Connection) -> Result<Vec<Device>, String> {
    let mut stmt = c
        .prepare("SELECT key, name, access, added_at FROM devices ORDER BY added_at DESC, key")
        .map_err(err)?;
    let rows = stmt.query_map([], row).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Device> {
    Ok(Device {
        key: r.get(0)?,
        name: r.get(1)?,
        access: r.get(2)?,
        added_at: r.get(3)?,
    })
}

fn granted(access: &str) -> Result<(), String> {
    match access {
        "full" | "read" => Ok(()),
        _ => Err(format!("{access} is not an access: give full or read.")),
    }
}
