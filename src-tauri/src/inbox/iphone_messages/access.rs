//! What macOS must allow before Harness can read and answer iPhone Messages, and the page of System Settings where the
//! user allows it.

use std::process::Command;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MissingAccess {
    /// To read the Messages and Contacts databases.
    FullDiskAccess,
    /// To ask the Messages app to send a reply.
    Automation,
}

impl MissingAccess {
    fn settings_page(self) -> &'static str {
        match self {
            MissingAccess::FullDiskAccess => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
            MissingAccess::Automation => "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation",
        }
    }
}

/// The access macOS refused last, until it is given.
static MISSING: Mutex<Option<MissingAccess>> = Mutex::new(None);

pub fn missing() -> Option<MissingAccess> {
    *MISSING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_missing(access: Option<MissingAccess>) {
    *MISSING.lock().unwrap_or_else(|e| e.into_inner()) = access;
}

/// Clears `access` once it works, leaving any other that is missing.
pub fn given(access: MissingAccess) {
    let mut missing = MISSING.lock().unwrap_or_else(|e| e.into_inner());
    if *missing == Some(access) {
        *missing = None;
    }
}

/// Opens System Settings where `access` is given.
pub fn open_settings(access: MissingAccess) -> Result<(), String> {
    let opened = Command::new("/usr/bin/open").arg(access.settings_page()).status().map_err(|e| format!("Could not open System Settings: {e}"))?;
    if opened.success() { Ok(()) } else { Err("Could not open System Settings.".into()) }
}
