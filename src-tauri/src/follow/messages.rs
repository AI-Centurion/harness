//! What a person in a room sends, and the parts of it that are passed on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A message larger than this is dropped.
const MAX_BYTES: usize = 256 * 1024;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum FromPerson {
    /// "Follow me": they present, from this view.
    Present { view: ViewChange },
    StopPresenting,
    Follow,
    StopFollowing,
    /// The presenter's view changed.
    View { view: ViewChange },
    /// Their cursor moved, or they drew.
    Pointer(Pointer),
    /// Sent now and then by someone presenting or following, so a connection lost without a word is noticed.
    Alive,
}

/// What changed in the presenter's view. `page` is given with every state when they moved to another page.
#[derive(Debug, Deserialize)]
pub(super) struct ViewChange {
    /// Goes up by one with each new page; a cursor names the page it is on.
    pub(super) page_number: u64,
    pub(super) page: Option<Value>,
    #[serde(default)]
    pub(super) states: BTreeMap<String, ScreenState>,
}

/// One thing about how a page is shown, such as an open tab or a scroll position.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(super) struct ScreenState {
    /// For what shows beside the page, such as the sidebar: the project it is about, or "" for what only the owner
    /// sees. None for a part of the page.
    #[serde(default)]
    pub(super) project: Option<String>,
    /// Null once it no longer shows.
    pub(super) value: Value,
}

/// A place on the screen: a part of the page and how far across and down it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Position {
    anchor: String,
    x: f64,
    y: f64,
    /// As `ScreenState::project`. It is only for deciding who gets the position.
    #[serde(default, skip_serializing)]
    pub(super) project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Line {
    /// Tells a line that goes on from a new one.
    pub(super) id: u64,
    /// One point is a click.
    pub(super) points: Vec<Position>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Pointer {
    pub(super) page_number: u64,
    /// Not given when it did not move; null when it left the page.
    #[serde(default, deserialize_with = "given")]
    pub(super) cursor: Option<Option<Position>>,
    #[serde(default)]
    pub(super) lines: Vec<Line>,
}

/// Tells a field that is null from one that is not there.
fn given<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Position>>, D::Error> {
    Option::<Position>::deserialize(d).map(Some)
}

pub(super) fn read(message: Value) -> Option<FromPerson> {
    if message.to_string().len() > MAX_BYTES {
        return None;
    }
    serde_json::from_value(message).ok()
}
