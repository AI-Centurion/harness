//! The people who have one chat open, who of them presents, and what each is sent.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde_json::{json, Value};

use super::guest_page::{may_see, may_see_part};
use super::messages::{FromPerson, Line, Pointer, Position, ScreenState, ViewChange};
use super::Joining;

/// Points waiting for the next send beyond this many are dropped.
const MAX_WAITING_POINTS: usize = 4000;

struct Person {
    id: u64,
    joined: Joining,
    /// The lowest number nobody else in the room has; the page picks the color.
    color: usize,
    following: bool,
    /// Whether they may see the page they were last sent, by its number.
    shown: Option<(u64, bool)>,
}

struct PresentedView {
    page_number: u64,
    page: Value,
    states: BTreeMap<String, ScreenState>,
}

/// What one person did since the last send.
#[derive(Default)]
struct Waiting {
    cursor: Option<Option<Position>>,
    lines: Vec<Line>,
}

pub(super) struct Room {
    chat: i64,
    people: Vec<Person>,
    presenter: Option<u64>,
    view: Option<PresentedView>,
    waiting: BTreeMap<u64, Waiting>,
}

impl Room {
    pub(super) fn new(chat: i64) -> Self {
        Room { chat, people: Vec::new(), presenter: None, view: None, waiting: BTreeMap::new() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.people.is_empty()
    }

    pub(super) fn join(&mut self, id: u64, joined: Joining) {
        let color = (0..).find(|n| self.people.iter().all(|p| p.color != *n)).unwrap_or_default();
        self.people.push(Person { id, joined, color, following: false, shown: None });
        self.send_people();
    }

    pub(super) fn leave(&mut self, id: u64) {
        self.remove(|p| p.id == id);
    }

    pub(super) fn remove_mac_window(&mut self) {
        self.remove(|p| p.joined.mac_window);
    }

    pub(super) fn remove_guest(&mut self, login: &str) {
        self.remove(|p| p.joined.guest_login.as_deref() == Some(login));
    }

    fn remove(&mut self, gone: impl Fn(&Person) -> bool) {
        let ids: Vec<u64> = self.people.iter().filter(|p| gone(p)).map(|p| p.id).collect();
        if ids.is_empty() {
            return;
        }
        self.people.retain(|p| !ids.contains(&p.id));
        ids.iter().for_each(|id| self.forget(*id));
        self.send_people();
    }

    /// Stops `id` presenting or following.
    pub(super) fn stop(&mut self, id: u64) {
        let Some(person) = self.person(id) else { return };
        let following = std::mem::take(&mut person.following);
        if following || self.presenter == Some(id) {
            self.forget(id);
            self.send_people();
        }
    }

    /// Ends what `id` presented, which ends the following too, and drops what they pointed at.
    fn forget(&mut self, id: u64) {
        self.waiting.remove(&id);
        if self.presenter == Some(id) {
            self.presenter = None;
            self.view = None;
            self.waiting.clear();
            self.people.iter_mut().for_each(|p| p.following = false);
        }
    }

    pub(super) fn receive(&mut self, c: &Connection, id: u64, message: FromPerson, worktrees: fn(Vec<String>) -> Vec<String>) {
        match message {
            FromPerson::Present { view } => {
                if !self.may_present(c, id, &view, worktrees) {
                    return;
                }
                self.presenter = Some(id);
                self.view = None;
                self.waiting.clear();
                for p in &mut self.people {
                    (p.following, p.shown) = (p.id != id, None);
                }
                self.send_people();
                self.change_view(c, view, worktrees);
            }
            FromPerson::View { view } => {
                if self.presenter == Some(id) && self.may_present(c, id, &view, worktrees) {
                    self.change_view(c, view, worktrees);
                }
            }
            FromPerson::Follow => {
                if self.presenter.is_none_or(|p| p == id) {
                    return;
                }
                let Some(person) = self.person(id) else { return };
                (person.following, person.shown) = (true, None);
                self.send_people();
                self.send_view(c, None, worktrees);
            }
            FromPerson::StopPresenting | FromPerson::StopFollowing => self.stop(id),
            // `super::receive` passes a pointer to `point`, which needs no database.
            FromPerson::Pointer(_) | FromPerson::Alive => {}
        }
    }

    /// Whether `id` could open the page they present: a guest cannot lead others to one that is closed to them.
    fn may_present(&self, c: &Connection, id: u64, view: &ViewChange, worktrees: fn(Vec<String>) -> Vec<String>) -> bool {
        let Some(person) = self.people.iter().find(|p| p.id == id) else { return false };
        match (&person.joined.guest_login, &view.page) {
            (Some(login), Some(page)) => may_see(c, login, self.chat, page, worktrees).unwrap_or(false),
            _ => true,
        }
    }

    fn change_view(&mut self, c: &Connection, change: ViewChange, worktrees: fn(Vec<String>) -> Vec<String>) {
        let states = change.states.clone();
        match (change.page, &mut self.view) {
            (Some(page), view) => {
                // What shows beside the page stays; what was on the page went with it.
                let mut kept = view.take().map(|v| v.states).unwrap_or_default();
                kept.retain(|_, state| state.project.is_some());
                *view = Some(PresentedView { page_number: change.page_number, page, states: kept });
            }
            (None, Some(view)) if view.page_number == change.page_number => {}
            _ => return,
        }
        if let Some(view) = &mut self.view {
            view.states.extend(change.states);
            view.states.retain(|_, state| !state.value.is_null());
        }
        self.send_view(c, Some(&states), worktrees);
    }

    /// Sends the view to everyone following: all of it to those who do not have this page yet, else only `changed`.
    fn send_view(&mut self, c: &Connection, changed: Option<&BTreeMap<String, ScreenState>>, worktrees: fn(Vec<String>) -> Vec<String>) {
        let Some(view) = &self.view else { return };
        for person in self.people.iter_mut().filter(|p| p.following) {
            let before = person.shown;
            let guest = person.joined.guest_login.as_deref();
            let visible = match guest {
                Some(login) => can_see(c, login, self.chat, view, before, worktrees),
                None => true,
            };
            person.shown = Some((view.page_number, visible));
            if !visible {
                if before.is_none_or(|(_, visible)| visible) {
                    (person.joined.send)(json!({ "hidden": true }));
                }
                continue;
            }
            let has_page = before == Some((view.page_number, true));
            if has_page && changed.is_none() {
                continue;
            }
            let states: BTreeMap<&str, &Value> = changed
                .filter(|_| has_page)
                .unwrap_or(&view.states)
                .iter()
                .filter(|(_, state)| guest.is_none_or(|login| may_see_part(c, login, self.chat, state.project.as_deref()).unwrap_or(false)))
                .map(|(key, state)| (key.as_str(), &state.value))
                .collect();
            if has_page && states.is_empty() {
                continue;
            }
            let page = (!has_page).then_some(&view.page);
            (person.joined.send)(json!({ "view": { "page_number": view.page_number, "page": page, "states": states } }));
        }
    }

    /// Keeps where someone points for the next send. True when that send is still to be started.
    pub(super) fn point(&mut self, id: u64, pointer: Pointer) -> bool {
        let presents = self.presenter == Some(id);
        // A cursor on the page before this one would land in the wrong place, or tell a guest about a hidden page.
        let on_page = self.view.as_ref().is_some_and(|v| v.page_number == pointer.page_number);
        let sees_page = self.person(id).is_some_and(|p| presents || (p.following && p.shown == Some((pointer.page_number, true))));
        if !on_page || !sees_page {
            return false;
        }
        let start = self.waiting.is_empty();
        let points: usize = self.waiting.values().flat_map(|w| &w.lines).map(|l| l.points.len()).sum();
        let waiting = self.waiting.entry(id).or_default();
        if pointer.cursor.is_some() {
            waiting.cursor = pointer.cursor;
        }
        if points < MAX_WAITING_POINTS {
            waiting.lines.extend(pointer.lines);
        }
        start
    }

    /// Sends the waiting cursors and lines to everyone who sees the page, but not back to who they are from.
    pub(super) fn send_pointers(&mut self, c: &Connection) {
        let waiting = std::mem::take(&mut self.waiting);
        let Some(view) = &self.view else { return };
        for person in &self.people {
            let presents = self.presenter == Some(person.id);
            if !presents && !(person.following && person.shown == Some((view.page_number, true))) {
                continue;
            }
            let guest = person.joined.guest_login.as_deref();
            let project = view.page["project"].as_str();
            let gets = |project: Option<&str>| guest.is_none_or(|login| may_see_part(c, login, self.chat, project).unwrap_or(false));
            // Asked again each time: the project may have left the chat since the page was sent.
            if !gets(project) {
                continue;
            }
            let pointers: Vec<Value> = waiting.iter().filter(|(from, _)| **from != person.id).filter_map(|(from, w)| pointer_for(*from, w, &gets)).collect();
            if !pointers.is_empty() {
                (person.joined.send)(json!({ "pointers": pointers, "page_number": view.page_number }));
            }
        }
    }

    fn person(&mut self, id: u64) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.id == id)
    }

    fn send_people(&self) {
        let people: Vec<Value> =
            self.people.iter().map(|p| json!({ "id": p.id, "name": p.joined.name, "color": p.color, "following": p.following })).collect();
        for person in &self.people {
            (person.joined.send)(json!({ "people": people, "you": person.id, "presenter": self.presenter }));
        }
    }
}

/// Whether guest `login` may see `view`: worked out for a new page, and after that only whether they still reach its
/// project, as the whole check reads the project's working trees.
fn can_see(c: &Connection, login: &str, chat: i64, view: &PresentedView, before: Option<(u64, bool)>, worktrees: fn(Vec<String>) -> Vec<String>) -> bool {
    match before {
        Some((number, visible)) if number == view.page_number => visible && may_see_part(c, login, chat, view.page["project"].as_str()).unwrap_or(false),
        _ => may_see(c, login, chat, &view.page, worktrees).unwrap_or(false),
    }
}

/// `waiting` as someone gets it: without the positions on parts of the screen `gets` refuses.
fn pointer_for(from: u64, waiting: &Waiting, gets: &impl Fn(Option<&str>) -> bool) -> Option<Value> {
    let visible = |at: &Position| gets(at.project.as_deref());
    let lines: Vec<Line> = waiting
        .lines
        .iter()
        .map(|l| Line { id: l.id, points: l.points.iter().filter(|p| visible(p)).cloned().collect() })
        .filter(|l| !l.points.is_empty())
        .collect();
    let mut pointer = json!({ "from": from });
    if let Some(cursor) = &waiting.cursor {
        pointer["cursor"] = json!(cursor.as_ref().filter(|at| visible(at)));
    }
    if !lines.is_empty() {
        pointer["lines"] = json!(lines);
    }
    (waiting.cursor.is_some() || !lines.is_empty()).then_some(pointer)
}
