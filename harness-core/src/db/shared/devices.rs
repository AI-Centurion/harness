//! The owner's devices: paired, asking for access, or given it.

use super::*;

/// A tailnet device, as `tailscale whois` names it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Device {
    /// Tailscale's stable node ID.
    pub id: String,
    /// The Tailscale login of the person signed in on it.
    pub login: String,
    /// The device's name on the tailnet.
    pub name: String,
    pub os: String,
}

/// One of the owner's devices paired with the token on the Tailscale address: it gets full access.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Paired {
    pub device: Device,
    pub paired_at: String,
}

pub fn pin_device(c: &Connection, d: &Device) -> Result<(), String> {
    c.execute(
        &format!(
            "INSERT INTO paired_devices (device_id, login, name, os, paired_at) VALUES (?1, ?2, ?3, ?4, {NOW})
             ON CONFLICT (device_id) DO UPDATE SET login = ?2, name = ?3, os = ?4"
        ),
        params![d.id, d.login, d.name, d.os],
    )
    .map(drop)
    .map_err(err)
}

pub fn unpin_device(c: &Connection, id: &str) -> Result<(), String> {
    c.execute("DELETE FROM paired_devices WHERE device_id = ?1", [id])
        .map(drop)
        .map_err(err)
}

pub fn is_pinned(c: &Connection, id: &str) -> Result<bool, String> {
    c.query_row(
        "SELECT 1 FROM paired_devices WHERE device_id = ?1",
        [id],
        |_| Ok(()),
    )
    .optional()
    .map(|r| r.is_some())
    .map_err(err)
}

/// Oldest first.
pub fn paired_devices(c: &Connection) -> Result<Vec<Paired>, String> {
    let mut stmt = c.prepare("SELECT device_id, login, name, os, paired_at FROM paired_devices ORDER BY paired_at, device_id").map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Paired {
                device: Device {
                    id: r.get(0)?,
                    login: r.get(1)?,
                    name: r.get(2)?,
                    os: r.get(3)?,
                },
                paired_at: r.get(4)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// An unpaired device of the owner's that asked to read, and the answer: `asking`, `read` or `refused`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceRequest {
    pub device: Device,
    pub ip: String,
    pub access: String,
    pub asked_at: String,
}

/// The answer given for device `id`: `asking`, `read` or `refused`; None when it never asked.
pub fn device_access(c: &Connection, id: &str) -> Result<Option<String>, String> {
    c.query_row(
        "SELECT access FROM device_access WHERE device_id = ?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Records that device `d` asks to read. True when it had not asked before, so the Mac is told once.
pub fn ask_access(c: &Connection, d: &Device, ip: &str) -> Result<bool, String> {
    c.execute(
        &format!(
            "INSERT INTO device_access (device_id, login, name, os, ip, access, asked_at) VALUES (?1, ?2, ?3, ?4, ?5, 'asking', {NOW})
             ON CONFLICT (device_id) DO NOTHING"
        ),
        params![d.id, d.login, d.name, d.os, ip],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Answers device `id`'s request with `read` or `refused`. An error when it never asked.
pub fn set_device_access(c: &Connection, id: &str, access: &str) -> Result<(), String> {
    if !matches!(access, "read" | "refused") {
        return Err(format!("{access} is not an answer: give read or refused."));
    }
    match c
        .execute(
            "UPDATE device_access SET access = ?2 WHERE device_id = ?1",
            params![id, access],
        )
        .map_err(err)?
    {
        0 => Err("That device has not asked for access.".into()),
        _ => Ok(()),
    }
}

/// Forgets device `id`'s request and answer, so it asks again.
pub fn forget_device(c: &Connection, id: &str) -> Result<(), String> {
    c.execute("DELETE FROM device_access WHERE device_id = ?1", [id])
        .map(drop)
        .map_err(err)
}

/// Newest first.
pub fn device_requests(c: &Connection) -> Result<Vec<DeviceRequest>, String> {
    let mut stmt = c.prepare("SELECT device_id, login, name, os, ip, access, asked_at FROM device_access ORDER BY asked_at DESC, device_id").map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DeviceRequest {
                device: Device {
                    id: r.get(0)?,
                    login: r.get(1)?,
                    name: r.get(2)?,
                    os: r.get(3)?,
                },
                ip: r.get(4)?,
                access: r.get(5)?,
                asked_at: r.get(6)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
