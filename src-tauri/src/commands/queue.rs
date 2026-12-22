use std::path::Path;

use tauri::{AppHandle, Manager, State};

use crate::db;
use crate::{Db, with_db};
use crate::commands::prs::pr_action;
use crate::{agent, attachments, git, personas, queue, tmux, tools};

mod lists;
mod starts;
mod limits;
mod triage;
mod clarify;
mod item_changes;
mod finishing;
mod item_fields;
mod bundles;
pub(crate) use lists::*;
pub(crate) use starts::*;
pub(crate) use limits::*;
pub(crate) use triage::*;
pub(crate) use clarify::*;
pub(crate) use item_changes::*;
pub(crate) use finishing::*;
pub(crate) use item_fields::*;
pub(crate) use bundles::*;

#[cfg(test)]
mod tests;
