//! All database access. Plain functions over a `rusqlite::Connection`, no Tauri,
//! so a later daemon can use this module directly.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub archived: bool,
    pub created_at: String,
    pub updated_at: String,
    /// Remote Control sessions this project is linked to.
    pub session_ids: Vec<String>,
    /// Its project contexts: the repositories and folders added to it, in the order they were added.
    pub project_contexts: Vec<Folder>,
    /// Files added under Important files, in the order they were added.
    pub files: Vec<String>,
    /// Cloud sessions the app started for this project, oldest first; they may have ended since.
    pub cloud_sessions: Vec<Folder>,
    /// The saved Claude account (see accounts.rs) its sessions start under; None for the main login.
    pub account: Option<String>,
    /// What `account` signs in to: Claude for the main login.
    pub account_kind: crate::accounts::Kind,
    /// On Automatic (see `accounts::pick`): its own switch in the project menu if flipped, else the app-wide one in Settings.
    pub automatic: bool,
    /// Its queue workers and conversations start with the Production rules (tmux::PRODUCTION_RULES).
    pub production: bool,
    /// Dependabot's open pull requests count among the ones that concern the user: listed and counted when ready.
    pub dependabot_prs: bool,
    /// Folder paths whose own choice overrides `dependabot_prs` for that repository's pull requests.
    pub dependabot_overrides: HashMap<String, bool>,
    /// Its estimated percent of its account's five-hour and weekly limits (see `usage::shares`); set by `list_projects` only.
    pub usage: Option<[f64; 2]>,
    /// Its queue items in every section (working and Next): the rows `queue_items` returns.
    pub queue: usize,
    /// Its queue is paused (`queue::paused`); set by the `list_projects` command only.
    pub paused: bool,
    /// It is below the agent work line (`queue::below_line`); set by the `list_projects` command only.
    pub below_line: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Folder {
    pub path: String,
    /// The tmux session the app last started in this folder; it may have ended since. Only an older
    /// version of the app, which started one lead session per folder, set it for a project's folders.
    pub tmux_session: Option<String>,
}

pub const MAX_NAME_CHARS: usize = 80;

/// Schema steps in order. Step N (1-based) brings `PRAGMA user_version` to N.
/// Append new steps; never edit a shipped one.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE projects (
        id TEXT PRIMARY KEY NOT NULL,
        name TEXT NOT NULL,
        archived INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );",
    "ALTER TABLE projects ADD COLUMN session_id TEXT;",
    "CREATE TABLE project_sessions (
        project_id TEXT NOT NULL REFERENCES projects(id),
        session_id TEXT NOT NULL,
        PRIMARY KEY (project_id, session_id)
    );
    INSERT INTO project_sessions (project_id, session_id)
        SELECT id, session_id FROM projects WHERE session_id IS NOT NULL;
    ALTER TABLE projects DROP COLUMN session_id;",
    "CREATE TABLE project_folders (
        project_id TEXT NOT NULL REFERENCES projects(id),
        path TEXT NOT NULL,
        tmux_session TEXT,
        PRIMARY KEY (project_id, path)
    );",
    "CREATE TABLE settings (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    );",
    // Separate from project_folders, which holds one tmux session per folder, so a cloud session
    // never replaces the folder's own one.
    "CREATE TABLE project_cloud_sessions (
        project_id TEXT NOT NULL REFERENCES projects(id),
        path TEXT NOT NULL,
        tmux_session TEXT NOT NULL,
        PRIMARY KEY (project_id, tmux_session)
    );",
    // One lead session per project, from older versions; project_folders.tmux_session is kept for the ones started per folder before.
    "ALTER TABLE projects ADD COLUMN tmux_session TEXT;",
    // Phones that turned on notifications (push.rs). `label` names the phone in the Pair phone dialog.
    "CREATE TABLE push_subscriptions (
        endpoint TEXT PRIMARY KEY NOT NULL,
        p256dh TEXT NOT NULL,
        auth TEXT NOT NULL,
        label TEXT NOT NULL,
        added_at TEXT NOT NULL
    );",
    // A random id the phone's browser keeps, so a phone that subscribes again replaces its own row.
    "ALTER TABLE push_subscriptions ADD COLUMN device TEXT;",
    // Automatic moved from a project's account choice ("@auto") to its own switch; those projects keep it on.
    "INSERT OR REPLACE INTO settings (key, value)
        SELECT 'project_automatic:' || substr(key, 17), '1' FROM settings WHERE key LIKE 'project_account:%' AND value = '@auto';
    UPDATE settings SET value = '' WHERE key LIKE 'project_account:%' AND value = '@auto';",
    // Created the tables of the Slack integration, since removed. Kept as an empty step so later step numbers stay
    // the same for databases that ran it.
    "",
    // Files the user added under Important files, each inside one of the project's folders when added.
    "CREATE TABLE project_files (
        project_id TEXT NOT NULL REFERENCES projects(id),
        path TEXT NOT NULL,
        PRIMARY KEY (project_id, path)
    );",
    // The sidebar order, set by dragging. Filled from the old order (most recently updated first) so nothing moves.
    "ALTER TABLE projects ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
    UPDATE projects SET position = (SELECT COUNT(*) FROM projects p
        WHERE p.updated_at > projects.updated_at OR (p.updated_at = projects.updated_at AND p.rowid > projects.rowid));",
    // The project's queue of work (see queue.rs). The brief's files and approach are a markdown file per item.
    "CREATE TABLE queue_items (
        id INTEGER PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id),
        position INTEGER NOT NULL,
        state TEXT NOT NULL,
        text TEXT NOT NULL,
        images TEXT NOT NULL,
        description TEXT,
        persona TEXT,
        model TEXT,
        model_reason TEXT,
        size TEXT,
        run_when TEXT NOT NULL DEFAULT 'now',
        overlaps TEXT NOT NULL DEFAULT '[]',
        note TEXT,
        triager_session_id TEXT,
        error TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );",
    // The worker a queue item runs in (queue.rs): its tmux pane and session, and its branch and working tree.
    "ALTER TABLE queue_items ADD COLUMN worker_pane TEXT;
    ALTER TABLE queue_items ADD COLUMN worker_session_id TEXT;
    ALTER TABLE queue_items ADD COLUMN branch TEXT;
    ALTER TABLE queue_items ADD COLUMN worktree TEXT;",
    // Worker starts that failed or died without a report since the last brief, and the report of a worker that
    // stopped without finishing, while the triager rewrites the brief from it.
    "ALTER TABLE queue_items ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_items ADD COLUMN worker_report TEXT;",
    // A finished item's pull request while its checks run, and the items Harness adds for merged pull requests and
    // failed checks (queue.rs).
    "ALTER TABLE queue_items ADD COLUMN kind TEXT;
    ALTER TABLE queue_items ADD COLUMN pr_number INTEGER;
    ALTER TABLE queue_items ADD COLUMN pr_url TEXT;
    ALTER TABLE queue_items ADD COLUMN pr_folder TEXT;
    ALTER TABLE queue_items ADD COLUMN checks_head TEXT;
    ALTER TABLE queue_items ADD COLUMN pr_failure TEXT;",
    // Whether the triager judged an item a bug or a feature; NULL for items triaged before this.
    "ALTER TABLE queue_items ADD COLUMN category TEXT;",
    // A judge item's answer, `yes` or `no`, to whether its pull request may merge without the user, and why (queue.rs).
    "ALTER TABLE queue_items ADD COLUMN verdict TEXT;
    ALTER TABLE queue_items ADD COLUMN verdict_reason TEXT;",
    // The conversation that added an item without the user (`harness queue cleanup`, main.rs), by its first line.
    "ALTER TABLE queue_items ADD COLUMN added_by TEXT;",
    // Judge items are no longer made; drop those already in the queue (their brief files stay on disk).
    "DELETE FROM queue_items WHERE kind = 'judge';",
    // The judge's verdict on each open pull request at the head commit it read (queue.rs `judge_prs`); one row per
    // pull request, replaced when its head moves. `judged_at` is in Unix seconds.
    "CREATE TABLE pr_verdicts (
        folder TEXT NOT NULL,
        number INTEGER NOT NULL,
        head TEXT NOT NULL,
        yes INTEGER NOT NULL,
        reason TEXT NOT NULL,
        judged_at INTEGER NOT NULL,
        PRIMARY KEY (folder, number)
    );",
    // An item that waits for the night and empty queues before it starts (queue.rs `to_start`).
    "ALTER TABLE queue_items ADD COLUMN overnight INTEGER NOT NULL DEFAULT 0;",
    // The pull requests a `merged` item cleans up after, as a JSON list of `MergedPr`; NULL for items added before
    // one item could cover several (they cover `pr_number` only).
    "ALTER TABLE queue_items ADD COLUMN merged_prs TEXT;",
    // The queue's pause became one per project (queue.rs `paused`): a global pause carries over to every project.
    "INSERT INTO settings (key, value) SELECT 'queue_paused_projects', json_group_array(id) FROM projects
         WHERE EXISTS (SELECT 1 FROM settings WHERE key = 'queue_paused' AND value = '1') HAVING count(*) > 0;
     DELETE FROM settings WHERE key = 'queue_paused';",
    // Finished, failed and discarded items are archived, not deleted (`archive_queue_item`): `archived_at` is set, `state`
    // stays as it was at the end, `deleted` is 1 for an item the user discarded, and `mode` is the project's quality
    // mode (production or prototype) when it was archived. An archived row's state no longer changes.
    "ALTER TABLE queue_items ADD COLUMN archived_at TEXT;
    ALTER TABLE queue_items ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_items ADD COLUMN mode TEXT;
    CREATE TRIGGER queue_items_archived BEFORE UPDATE OF state ON queue_items
        WHEN OLD.archived_at IS NOT NULL AND NEW.state IS NOT OLD.state BEGIN SELECT RAISE(IGNORE); END;",
    // Each item's touch points, for its times (`times`): `kind` is a state it entered, `created`, `archived`, `report`,
    // `asked`/`answered` (a question to the user), `conflict`/`conflict_cleared`, `checks_run` (detail: a JSON
    // `{head, started, finished, passed}`) or `action` (detail: what the user did). States are written by the triggers.
    "CREATE TABLE queue_events (item_id INTEGER NOT NULL, at TEXT NOT NULL, kind TEXT NOT NULL, detail TEXT);
    CREATE INDEX queue_events_item ON queue_events (item_id, at);
    CREATE TRIGGER queue_events_created AFTER INSERT ON queue_items BEGIN
        INSERT INTO queue_events VALUES (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'created', NULL),
            (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), NEW.state, NULL);
    END;
    CREATE TRIGGER queue_events_state AFTER UPDATE OF state ON queue_items WHEN NEW.state IS NOT OLD.state BEGIN
        INSERT INTO queue_events VALUES (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), NEW.state, NULL);
    END;
    CREATE TRIGGER queue_events_archived AFTER UPDATE OF archived_at ON queue_items
        WHEN OLD.archived_at IS NULL AND NEW.archived_at IS NOT NULL BEGIN
        INSERT INTO queue_events VALUES (NEW.id, NEW.archived_at, 'archived', NULL);
    END;",
    // Items spawned by others (`set_spawn`): `parent_id` is the item that led to it, `group_id` the first item of the
    // chain (its own id for an item nothing spawned), `spawn_type` `before_pr` or `follow_up` (whether the parent had
    // opened its pull request yet), and `spawn_kind` proposed, cleanup, checks, conflict, change or merged.
    "ALTER TABLE queue_items ADD COLUMN group_id INTEGER;
    ALTER TABLE queue_items ADD COLUMN parent_id INTEGER;
    ALTER TABLE queue_items ADD COLUMN spawn_type TEXT;
    ALTER TABLE queue_items ADD COLUMN spawn_kind TEXT;
    UPDATE queue_items SET group_id = id;
    CREATE TRIGGER queue_items_group AFTER INSERT ON queue_items WHEN NEW.group_id IS NULL BEGIN
        UPDATE queue_items SET group_id = NEW.id WHERE id = NEW.id;
    END;",
    // What each session of an item used (`save_usage`): role triager, worker or conversation; `attempt` counts the
    // item's sessions in that role from 1, and `session` keeps a session's row one however often it is saved.
    "CREATE TABLE queue_usage (item_id INTEGER NOT NULL, role TEXT NOT NULL, attempt INTEGER NOT NULL, session TEXT NOT NULL,
        model TEXT, input INTEGER NOT NULL, output INTEGER NOT NULL, cache_read INTEGER NOT NULL, cache_write INTEGER NOT NULL,
        agent_secs REAL NOT NULL, UNIQUE (item_id, role, session));
    CREATE TABLE queue_tool_calls (item_id INTEGER NOT NULL, role TEXT NOT NULL, attempt INTEGER NOT NULL, tool TEXT NOT NULL,
        program TEXT NOT NULL, calls INTEGER NOT NULL);
    CREATE INDEX queue_tool_calls_item ON queue_tool_calls (item_id);",
    // The last pull request view fetched (`git::pull_request_diff`'s JSON as text), shown at once when the view opens.
    "CREATE TABLE pr_views (folder TEXT NOT NULL, number INTEGER NOT NULL, data TEXT NOT NULL, fetched_at TEXT NOT NULL,
        PRIMARY KEY (folder, number));",
    // Agents run as `claude -p` (agent.rs), by handle: where reading their outbox resumes, and the permission and
    // question requests already answered, so none shows twice.
    "CREATE TABLE agent_outboxes (handle TEXT PRIMARY KEY, offset INTEGER NOT NULL);
    CREATE TABLE agent_answered (handle TEXT NOT NULL, request_id TEXT NOT NULL, PRIMARY KEY (handle, request_id));",
    // How a worker or conversation runs now (`json` or `terminal`), and its JSON agent's folder name under
    // `agents/`, kept while it runs in a terminal so "Back to JSON" resumes the same agent.
    "ALTER TABLE queue_items ADD COLUMN agent_kind TEXT;
    ALTER TABLE queue_items ADD COLUMN agent_folder TEXT;",
    // The triager's short name for the item, which its branch is made from (queue.rs `free_branch`).
    "ALTER TABLE queue_items ADD COLUMN name TEXT;",
    // An agent, not the user, wrote the item's text: triage keeps its text and does not reword it, but still writes the short description.
    "ALTER TABLE queue_items ADD COLUMN agent_written INTEGER NOT NULL DEFAULT 0;",
    // Why the item waits for a working tree (git.rs `take_slot`), and since when (Unix seconds), for serving the oldest first.
    "ALTER TABLE queue_items ADD COLUMN waiting TEXT;
    ALTER TABLE queue_items ADD COLUMN waiting_since INTEGER;",
    // A project's folders are called its project contexts; the rename keeps the rows.
    "ALTER TABLE project_folders RENAME TO project_contexts;",
    // The triager's questions about an unclear item, as a JSON array, while it waits in `clarify` for the user's answers.
    "ALTER TABLE queue_items ADD COLUMN clarify TEXT;",
    // A project context's folders (ending in `/`, `./` for the context itself) and files, as git tracks them, with a
    // file's line count and a short description where the mapper (context_map.rs) wrote one. The triager's map.
    "CREATE TABLE context_entries (project_id TEXT NOT NULL, context TEXT NOT NULL, path TEXT NOT NULL, lines INTEGER,
        description TEXT, PRIMARY KEY (project_id, context, path));",
    // An item the user paused (queue.rs `to_start`): it does not start until resumed; items below it still do.
    "ALTER TABLE queue_items ADD COLUMN paused INTEGER NOT NULL DEFAULT 0;",
    // A running worker's number, shown on its robot (`start_work`): the lowest no other live pane holds, across
    // projects; cleared when its pane ends.
    "ALTER TABLE queue_items ADD COLUMN agent_number INTEGER;",
    // A held item whose text was edited is triaged again at once; its new brief puts it back on hold, not in the queue.
    "ALTER TABLE queue_items ADD COLUMN hold_after_triage INTEGER NOT NULL DEFAULT 0;",
    // The working tree taken from the item while its worker was idle, for a waiting item (queue.rs `take_slot_for`);
    // None once the worker has a tree again (commands/queue.rs `worktree_cli`).
    "ALTER TABLE queue_items ADD COLUMN taken_tree TEXT;",
    // Every name an agent was given (names.rs `next_name`), never reused: the task it works on and its Claude Code
    // session; and the name of each task's agent, which keeps it across restarts.
    "CREATE TABLE agent_names (name TEXT NOT NULL UNIQUE, task_id INTEGER, session_id TEXT);
    ALTER TABLE queue_items ADD COLUMN agent_name TEXT;",
    // Sharing over the tailnet (remote.rs, db/shared.rs): the people invited to read, by Tailscale login; the
    // owner's devices paired with the token, by Tailscale device ID; and the owner's other devices that asked to
    // read, with the answer (`asking`, `read` or `refused`).
    "CREATE TABLE invites (login TEXT PRIMARY KEY, name TEXT NOT NULL, added_at TEXT NOT NULL);
    CREATE TABLE paired_devices (device_id TEXT PRIMARY KEY, login TEXT NOT NULL, name TEXT NOT NULL, os TEXT NOT NULL,
        paired_at TEXT NOT NULL);
    CREATE TABLE device_access (device_id TEXT PRIMARY KEY, login TEXT NOT NULL, name TEXT NOT NULL, os TEXT NOT NULL,
        ip TEXT NOT NULL, access TEXT NOT NULL, asked_at TEXT NOT NULL);",
    // The chat between the owner, the people invited and Claude (db/shared.rs). `kind`: `message`, `claude` (Claude's
    // answer), `delivery` (a conversation delivered to Claude, `delivery_id`), `added` (Claude joined) or `withdrawn`.
    // A delivery holds the text Claude may read: `entries` of a conversation's log entries, the last at `last_time`.
    "CREATE TABLE chat_messages (id INTEGER PRIMARY KEY, author TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
        at TEXT NOT NULL, kind TEXT NOT NULL, delivery_id INTEGER);
    CREATE TABLE chat_deliveries (id INTEGER PRIMARY KEY, session_id TEXT NOT NULL, transcript TEXT NOT NULL,
        conversation TEXT NOT NULL, by_name TEXT NOT NULL, entries INTEGER NOT NULL, last_time TEXT NOT NULL,
        text TEXT NOT NULL, at TEXT NOT NULL, revoked_at TEXT);",
    // A delivery is of any pane, not only a conversation's log: `kind` names the pane (log, assistant, brief,
    // archived, metrics, pr, branch-diff, file or artifact) and `key` which one (db/shared.rs `Delivery`). `link` is
    // the address a delivery line opens, where there is one. Deliveries made before were all of logs, keyed by the
    // session, with the transcript after a `/` when it differs.
    "CREATE TABLE chat_deliveries_new (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL, name TEXT NOT NULL,
        link TEXT, by_name TEXT NOT NULL, entries INTEGER NOT NULL, last_time TEXT NOT NULL, text TEXT NOT NULL,
        at TEXT NOT NULL, revoked_at TEXT);
    INSERT INTO chat_deliveries_new (id, kind, key, name, by_name, entries, last_time, text, at, revoked_at)
        SELECT id, 'log', CASE WHEN session_id = transcript THEN session_id ELSE session_id || '/' || transcript END,
            conversation, by_name, entries, last_time, text, at, revoked_at FROM chat_deliveries;
    DROP TABLE chat_deliveries;
    ALTER TABLE chat_deliveries_new RENAME TO chat_deliveries;",
    // A deleted project's queue items stay, archived (`delete_project`), so `project_id` no longer references
    // `projects`: the foreign key made deleting any project that ever had an item fail. Dropping the table drops its
    // triggers, so they are made again as they were.
    "CREATE TABLE queue_items_new (
        id INTEGER PRIMARY KEY,
        project_id TEXT NOT NULL,
        position INTEGER NOT NULL,
        state TEXT NOT NULL,
        text TEXT NOT NULL,
        images TEXT NOT NULL,
        description TEXT,
        persona TEXT,
        model TEXT,
        model_reason TEXT,
        size TEXT,
        run_when TEXT NOT NULL DEFAULT 'now',
        overlaps TEXT NOT NULL DEFAULT '[]',
        note TEXT,
        triager_session_id TEXT,
        error TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        worker_pane TEXT,
        worker_session_id TEXT,
        branch TEXT,
        worktree TEXT,
        attempts INTEGER NOT NULL DEFAULT 0,
        worker_report TEXT,
        kind TEXT,
        pr_number INTEGER,
        pr_url TEXT,
        pr_folder TEXT,
        checks_head TEXT,
        pr_failure TEXT,
        category TEXT,
        verdict TEXT,
        verdict_reason TEXT,
        added_by TEXT,
        overnight INTEGER NOT NULL DEFAULT 0,
        merged_prs TEXT,
        archived_at TEXT,
        deleted INTEGER NOT NULL DEFAULT 0,
        mode TEXT,
        group_id INTEGER,
        parent_id INTEGER,
        spawn_type TEXT,
        spawn_kind TEXT,
        agent_kind TEXT,
        agent_folder TEXT,
        name TEXT,
        agent_written INTEGER NOT NULL DEFAULT 0,
        waiting TEXT,
        waiting_since INTEGER,
        clarify TEXT,
        paused INTEGER NOT NULL DEFAULT 0,
        agent_number INTEGER,
        hold_after_triage INTEGER NOT NULL DEFAULT 0,
        taken_tree TEXT,
        agent_name TEXT
    );
    INSERT INTO queue_items_new SELECT * FROM queue_items;
    DROP TABLE queue_items;
    ALTER TABLE queue_items_new RENAME TO queue_items;
    CREATE TRIGGER queue_items_archived BEFORE UPDATE OF state ON queue_items
        WHEN OLD.archived_at IS NOT NULL AND NEW.state IS NOT OLD.state BEGIN SELECT RAISE(IGNORE); END;
    CREATE TRIGGER queue_events_created AFTER INSERT ON queue_items BEGIN
        INSERT INTO queue_events VALUES (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'created', NULL),
            (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), NEW.state, NULL);
    END;
    CREATE TRIGGER queue_events_state AFTER UPDATE OF state ON queue_items WHEN NEW.state IS NOT OLD.state BEGIN
        INSERT INTO queue_events VALUES (NEW.id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), NEW.state, NULL);
    END;
    CREATE TRIGGER queue_events_archived AFTER UPDATE OF archived_at ON queue_items
        WHEN OLD.archived_at IS NULL AND NEW.archived_at IS NOT NULL BEGIN
        INSERT INTO queue_events VALUES (NEW.id, NEW.archived_at, 'archived', NULL);
    END;
    CREATE TRIGGER queue_items_group AFTER INSERT ON queue_items WHEN NEW.group_id IS NULL BEGIN
        UPDATE queue_items SET group_id = NEW.id WHERE id = NEW.id;
    END;",
    // A chat question put to a vote (db/shared.rs `start_vote`): `message_id` is the question's line, `choices` a JSON
    // array, `started_by` the login of who started it and `name` theirs, `owner_name` the owner's name at the start,
    // for naming the owner among those who did not vote. Each person in the chat casts one ballot. When the vote
    // closes, `result` holds its JSON (`VoteResult`) and a chat line of kind `vote` with `vote_id` shows it.
    "CREATE TABLE chat_votes (id INTEGER PRIMARY KEY, message_id INTEGER NOT NULL, question TEXT NOT NULL,
        choices TEXT NOT NULL, started_by TEXT NOT NULL, name TEXT NOT NULL, owner_name TEXT NOT NULL,
        ends_at TEXT NOT NULL, closed_at TEXT, result TEXT);
    CREATE TABLE chat_ballots (vote_id INTEGER NOT NULL, login TEXT NOT NULL, name TEXT NOT NULL, choice TEXT NOT NULL,
        UNIQUE (vote_id, login));
    ALTER TABLE chat_messages ADD COLUMN vote_id INTEGER;",
    // Messages `harness message` left for a conversation, run from outside the app (a launchd or cron job); the app's
    // queue loop posts each into its conversation and then deletes it (queue.rs `deliver_messages`).
    "CREATE TABLE pending_messages (id INTEGER PRIMARY KEY, item_id INTEGER NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL);",
    // Several chats at once (db/shared.rs `Chat`), each with the projects its guests and its Claude may read
    // (`chat_projects`); an invite and a message belong to one chat. An ended chat keeps its row, with `ended_at`, so
    // its id is never given to another. The one chat there was becomes chat 1, if anything was in it, and a vote
    // belongs to its question's chat.
    "CREATE TABLE chats (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, created_at TEXT NOT NULL, ended_at TEXT, view TEXT, view_seq INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE chat_projects (chat_id INTEGER NOT NULL, project TEXT NOT NULL, PRIMARY KEY (chat_id, project));
    INSERT INTO chats (id, title, created_at)
        SELECT 1, 'Chat', strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE EXISTS (SELECT 1 FROM chat_messages) OR EXISTS (SELECT 1 FROM invites);
    CREATE TABLE invites_new (chat_id INTEGER NOT NULL, login TEXT NOT NULL, name TEXT NOT NULL, added_at TEXT NOT NULL,
        PRIMARY KEY (chat_id, login));
    INSERT INTO invites_new (chat_id, login, name, added_at) SELECT 1, login, name, added_at FROM invites;
    DROP TABLE invites;
    ALTER TABLE invites_new RENAME TO invites;
    ALTER TABLE chat_messages ADD COLUMN chat_id INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE chat_votes ADD COLUMN chat_id INTEGER NOT NULL DEFAULT 1;",
    // Nothing is delivered to Claude any more: each chat's Claude reads its projects with tools (tools.rs). The lines
    // that told of deliveries and withdrawals go with them.
    "DELETE FROM chat_messages WHERE kind IN ('delivery', 'withdrawn');
    ALTER TABLE chat_messages DROP COLUMN delivery_id;
    DROP TABLE chat_deliveries;",
    // A chat whose context is All (db/shared.rs `chat_scope`): its guests and its Claude read every project, including
    // ones added after it started; `chat_projects` holds its list only while the flag is off. Chats started before
    // keep their list.
    "ALTER TABLE chats ADD COLUMN all_projects INTEGER NOT NULL DEFAULT 0;",
    // A message Harness writes itself (queue.rs `announce_commands`) waits with the others, and goes in after Harness's
    // marker; it may be for a queue worker too, not only a conversation.
    "ALTER TABLE pending_messages ADD COLUMN harness INTEGER NOT NULL DEFAULT 0;",
    // An item Harness adds at night (overnight.rs): its pull request waits for the user rather than merging by itself,
    // and the model it was added with outlasts triage.
    "ALTER TABLE queue_items ADD COLUMN no_automerge INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_items ADD COLUMN fixed_model TEXT;",
    // The triager's judgement that the item's pull request could merge without a person reading it, once deklonked
    // and green, and why. Only recorded and shown for now: nothing merges on it.
    "ALTER TABLE queue_items ADD COLUMN automerge INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_items ADD COLUMN automerge_reason TEXT;",
];

const COLUMNS: &str = "id, name, archived, created_at, updated_at";

// ISO 8601 UTC with milliseconds, e.g. 2026-12-05T14:03:07.412Z.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Opens (creating if needed) the database at `path` and brings its schema up to date.
/// Pass ":memory:" for an in-memory database.
pub fn open(path: impl AsRef<Path>) -> Result<Connection, String> {
    let mut conn = Connection::open(path).map_err(err)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Opens the app's existing database from outside the app (`harness queue add`), waiting up to 5 seconds for the
/// app's writes rather than failing with "database is locked".
pub fn open_existing(path: impl AsRef<Path>) -> Result<Connection, String> {
    let mut conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(err)?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction().map_err(err)?;
        tx.execute_batch(sql).map_err(err)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)
            .map_err(err)?;
        tx.commit().map_err(err)?;
    }
    Ok(())
}

/// Trims `name` and checks it is 1 to 80 characters (not bytes).
pub fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err("Project name cannot be empty.".into()),
        n if n > MAX_NAME_CHARS => Err(format!(
            "Project name must be {MAX_NAME_CHARS} characters or fewer (it is {n})."
        )),
        _ => Ok(name),
    }
}

impl Project {
    /// The paths of its project contexts, in the order they were added.
    pub fn context_paths(&self) -> Vec<&str> {
        self.project_contexts.iter().map(|f| f.path.as_str()).collect()
    }
}

/// In the sidebar order the user set by dragging; a new project goes first.
pub fn list_projects(conn: &Connection, include_archived: bool) -> Result<Vec<Project>, String> {
    let sql = format!(
        "SELECT {COLUMNS} FROM projects WHERE archived = 0 OR ?1
         ORDER BY position, rowid DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map([include_archived], to_project)
        .map_err(err)?;
    let projects: Vec<Project> = rows.collect::<Result<_, _>>().map_err(err)?;
    projects.into_iter().map(|p| with_sessions(conn, p)).collect()
}

pub fn create_project(conn: &Connection, name: &str) -> Result<Project, String> {
    let name = validate_name(name)?;
    let sql = format!(
        "INSERT INTO projects (id, name, archived, created_at, updated_at, position)
         VALUES (?1, ?2, 0, {NOW}, {NOW}, (SELECT COALESCE(MIN(position), 0) - 1 FROM projects)) RETURNING {COLUMNS}"
    );
    conn.query_row(
        &sql,
        params![uuid::Uuid::new_v4().to_string(), name],
        to_project,
    )
    .map_err(err)
}

pub fn rename_project(conn: &Connection, id: &str, name: &str) -> Result<Project, String> {
    let name = validate_name(name)?;
    update(conn, id, "name = ?2", params![id, name])
}

/// The setting that holds the ids of the projects below the agent work line in the left-hand list, as a JSON list:
/// none of their items start (`queue::below_line`). With none saved, the line sits at the bottom. Ids rather than a
/// place in the list, so a new project, which goes first, does not move the line.
pub const AGENT_LINE_BELOW: &str = "agent_line_below";

/// Saves the sidebar order and the agent work line together: the projects in `below` go below the line, and each id's
/// position is its index in `ids` once those below the line are moved after the rest, so the line is one boundary in
/// the order. Ids left out keep their positions.
pub fn reorder_projects(conn: &Connection, ids: &[String], below: &[String]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let (under, over): (Vec<&String>, Vec<&String>) = ids.iter().partition(|id| below.contains(id));
    for (i, id) in over.into_iter().chain(under).enumerate() {
        tx.execute("UPDATE projects SET position = ?1 WHERE id = ?2", params![i as i64, id]).map_err(err)?;
    }
    set_setting(&tx, AGENT_LINE_BELOW, &serde_json::to_string(below).map_err(|e| e.to_string())?)?;
    tx.commit().map_err(err)
}

pub fn archive_project(conn: &Connection, id: &str) -> Result<Project, String> {
    update(conn, id, "archived = 1", params![id])
}

pub fn unarchive_project(conn: &Connection, id: &str) -> Result<Project, String> {
    update(conn, id, "archived = 0", params![id])
}

/// The settings key of a project's instructions.
pub fn instructions_key(id: &str) -> String {
    format!("project_instructions:{id}")
}

/// The settings key of a project's last view and unsent text, one JSON object (see save_project_state).
pub fn state_key(id: &str) -> String {
    format!("project_state:{id}")
}

/// The settings key of a project's Claude account; absent or empty for the main login.
pub fn account_key(id: &str) -> String {
    format!("project_account:{id}")
}

/// The app-wide Automatic switch: "false" when off, on when never saved.
pub const AUTOMATIC: &str = "automatic";

/// The settings key of a project's own Automatic switch: "1" on, "0" off, absent to follow `AUTOMATIC`.
pub fn automatic_key(id: &str) -> String {
    format!("project_automatic:{id}")
}

/// The settings key of a project's production quality switch: "1" when on.
pub fn production_key(id: &str) -> String {
    format!("project_production:{id}")
}

/// The settings key of a project's Work in Progress Limit: how many of its queue items are worked on at a time.
pub fn working_limit_key(id: &str) -> String {
    format!("project_working_limit:{id}")
}

/// The settings key of a project's Dependabot pull requests switch: "0" when off, on when never saved.
pub fn dependabot_prs_key(id: &str) -> String {
    format!("project_dependabot_prs:{id}")
}

/// The settings key of a project's per-folder Dependabot choices: a JSON map from folder path to bool.
pub fn dependabot_overrides_key(id: &str) -> String {
    format!("project_dependabot_overrides:{id}")
}

/// Removes the project's rows and its instructions in one transaction; nothing on disk changes.
pub fn delete_project(conn: &Connection, id: &str) -> Result<(), String> {
    // Unchecked because the shared connection is only ever borrowed immutably.
    let tx = conn.unchecked_transaction().map_err(err)?;
    for table in ["project_sessions", "project_contexts", "project_cloud_sessions", "project_files", "context_entries"] {
        tx.execute(&format!("DELETE FROM {table} WHERE project_id = ?1"), [id]).map_err(err)?;
    }
    // Queue items stay, archived as discarded, so their numbers are never given out again and their records stay whole.
    tx.execute(&format!("UPDATE queue_items SET archived_at = {NOW}, deleted = 1, agent_number = NULL WHERE project_id = ?1 AND archived_at IS NULL"), [id]).map_err(err)?;
    for key in [instructions_key(id), state_key(id), account_key(id), automatic_key(id), production_key(id), dependabot_prs_key(id), dependabot_overrides_key(id)] {
        tx.execute("DELETE FROM settings WHERE key = ?1", [key]).map_err(err)?;
    }
    if tx.execute("DELETE FROM projects WHERE id = ?1", [id]).map_err(err)? == 0 {
        return Err(format!("No project with id {id}."));
    }
    tx.commit().map_err(err)
}

/// Links or unlinks one session. Leaves `updated_at` alone so the sidebar order does not change.
pub fn set_project_session(
    conn: &Connection,
    id: &str,
    session_id: &str,
    connected: bool,
) -> Result<Project, String> {
    let project = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
            [id],
            to_project,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No project with id {id}."))?;
    let sql = if connected {
        "INSERT OR IGNORE INTO project_sessions (project_id, session_id) VALUES (?1, ?2)"
    } else {
        "DELETE FROM project_sessions WHERE project_id = ?1 AND session_id = ?2"
    };
    conn.execute(sql, params![id, session_id]).map_err(err)?;
    with_sessions(conn, project)
}

/// Adds a project context (a repository or folder) to a project; returns false if it was already there. Leaves `updated_at` alone.
pub fn add_project_context(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute(
        "INSERT OR IGNORE INTO project_contexts (project_id, path) VALUES (?1, ?2)",
        params![id, path],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Takes a project context and its map off a project, never touching it on disk; returns false if it was not there.
pub fn remove_project_context(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute("DELETE FROM context_entries WHERE project_id = ?1 AND context = ?2", params![id, path]).map_err(err)?;
    let removed = tx.execute("DELETE FROM project_contexts WHERE project_id = ?1 AND path = ?2", params![id, path]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(removed == 1)
}

/// One folder or file of a project context's map (`context_entries`).
#[derive(Debug, Clone, PartialEq)]
pub struct ContextEntry {
    pub path: String,
    pub lines: Option<i64>,
    pub description: Option<String>,
}

/// The project contexts with no map yet, as (project id, path), oldest first.
pub fn unmapped_contexts(conn: &Connection) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT project_id, path FROM project_contexts c WHERE NOT EXISTS
                (SELECT 1 FROM context_entries e WHERE e.project_id = c.project_id AND e.context = c.path) ORDER BY rowid",
        )
        .map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The projects that have `path` as a project context.
pub fn projects_with_context(conn: &Connection, path: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT project_id FROM project_contexts WHERE path = ?1").map_err(err)?;
    let rows = stmt.query_map([path], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// A project context's map, in path order.
pub fn context_entries(conn: &Connection, id: &str, context: &str) -> Result<Vec<ContextEntry>, String> {
    let mut stmt = conn
        .prepare("SELECT path, lines, description FROM context_entries WHERE project_id = ?1 AND context = ?2 ORDER BY path")
        .map_err(err)?;
    let rows = stmt
        .query_map(params![id, context], |r| Ok(ContextEntry { path: r.get(0)?, lines: r.get(1)?, description: r.get(2)? }))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Makes a project context's map hold exactly `entries` (path, line count): adds the new ones, drops the gone ones and
/// keeps the descriptions of the rest. Nothing is written if the context was removed meanwhile.
pub fn sync_context_entries(conn: &Connection, id: &str, context: &str, entries: &[(String, Option<i64>)]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let exists: bool = tx
        .query_row("SELECT EXISTS (SELECT 1 FROM project_contexts WHERE project_id = ?1 AND path = ?2)", params![id, context], |r| r.get(0))
        .map_err(err)?;
    if !exists {
        return Ok(());
    }
    tx.execute("CREATE TEMP TABLE IF NOT EXISTS listed (path TEXT PRIMARY KEY)", []).map_err(err)?;
    tx.execute("DELETE FROM temp.listed", []).map_err(err)?;
    {
        let mut listed = tx.prepare("INSERT OR IGNORE INTO temp.listed VALUES (?1)").map_err(err)?;
        let mut upsert = tx
            .prepare(
                "INSERT INTO context_entries (project_id, context, path, lines) VALUES (?1, ?2, ?3, ?4)
                    ON CONFLICT (project_id, context, path) DO UPDATE SET lines = excluded.lines",
            )
            .map_err(err)?;
        for (path, lines) in entries {
            listed.execute([path]).map_err(err)?;
            upsert.execute(params![id, context, path, lines]).map_err(err)?;
        }
    }
    tx.execute(
        "DELETE FROM context_entries WHERE project_id = ?1 AND context = ?2 AND path NOT IN (SELECT path FROM temp.listed)",
        params![id, context],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM temp.listed", []).map_err(err)?;
    tx.commit().map_err(err)
}

/// Sets the descriptions of entries already in a project context's map; an empty one clears it. Unknown paths are skipped.
pub fn set_context_descriptions(conn: &Connection, id: &str, context: &str, descriptions: &[(String, String)]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    {
        let mut stmt = tx
            .prepare("UPDATE context_entries SET description = NULLIF(?4, '') WHERE project_id = ?1 AND context = ?2 AND path = ?3")
            .map_err(err)?;
        for (path, description) in descriptions {
            stmt.execute(params![id, context, path, description.trim()]).map_err(err)?;
        }
    }
    tx.commit().map_err(err)
}

/// Adds a file under the project's Important files; returns false if it was already there.
pub fn add_file(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute("INSERT OR IGNORE INTO project_files (project_id, path) VALUES (?1, ?2)", params![id, path])
        .map(|n| n == 1)
        .map_err(err)
}

/// Takes a file off the project's Important files, never touching it on disk; returns false if it was not there.
pub fn remove_file(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute("DELETE FROM project_files WHERE project_id = ?1 AND path = ?2", params![id, path])
        .map(|n| n == 1)
        .map_err(err)
}

/// Every file added under any project's Important files: the ones `files::read` may read besides its own list.
pub fn added_files(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT path FROM project_files").map_err(err)?;
    let paths = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(paths)
}

// shortcut: a row stays after its tmux session ends (the sidebar skips it); prune if the table grows.
pub fn add_cloud_session(conn: &Connection, id: &str, path: &str, tmux_session: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO project_cloud_sessions (project_id, path, tmux_session) VALUES (?1, ?2, ?3)",
        params![id, path, tmux_session],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_cloud_session(conn: &Connection, id: &str, tmux_session: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM project_cloud_sessions WHERE project_id = ?1 AND tmux_session = ?2",
        params![id, tmux_session],
    )
    .map(drop)
    .map_err(err)
}

/// A stored setting, or None if it was never saved.
pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()
        .map_err(err)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
        params![key, value],
    )
    .map(drop)
    .map_err(err)
}

/// Agent `handle`'s outbox offset and the ids of its requests already answered.
pub fn agent_state(conn: &Connection, handle: &str) -> Result<(u64, std::collections::HashSet<String>), String> {
    let offset: i64 = conn.query_row("SELECT offset FROM agent_outboxes WHERE handle = ?1", [handle], |r| r.get(0)).optional().map_err(err)?.unwrap_or(0);
    let mut stmt = conn.prepare("SELECT request_id FROM agent_answered WHERE handle = ?1").map_err(err)?;
    let answered = stmt.query_map([handle], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok((offset as u64, answered))
}

pub fn set_agent_offset(conn: &Connection, handle: &str, offset: u64) -> Result<(), String> {
    conn.execute(
        "INSERT INTO agent_outboxes (handle, offset) VALUES (?1, ?2) ON CONFLICT (handle) DO UPDATE SET offset = ?2",
        params![handle, offset as i64],
    )
    .map(drop)
    .map_err(err)
}

pub fn agent_answered(conn: &Connection, handle: &str, request_id: &str) -> Result<(), String> {
    conn.execute("INSERT OR IGNORE INTO agent_answered (handle, request_id) VALUES (?1, ?2)", params![handle, request_id]).map(drop).map_err(err)
}

/// Starts agent `handle`'s record afresh at outbox offset `offset`, with nothing answered.
pub fn reset_agent(conn: &Connection, handle: &str, offset: u64) -> Result<(), String> {
    conn.execute("DELETE FROM agent_answered WHERE handle = ?1", [handle]).map_err(err)?;
    set_agent_offset(conn, handle, offset)
}

/// Deletes saved rules written for the Orchestrator older versions started, so `tmux::DEFAULT_RULES` applies.
// Kept: the releases before v0.95.0 are still downloadable, and one can update straight to the newest.
pub fn forget_orchestrator_rules(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM settings WHERE key = 'rules' AND instr(value, 'You are the Orchestrator') > 0", [])
        .map(drop)
        .map_err(err)
}

/// Whether pull request `number`, read in `folder`, may merge without the user at head commit `head`, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub folder: String,
    pub number: i64,
    pub head: String,
    pub yes: bool,
    pub reason: String,
    /// Seconds since the verdict.
    pub age: i64,
}

pub fn verdicts(conn: &Connection) -> Result<Vec<Verdict>, String> {
    let mut stmt = conn
        .prepare("SELECT folder, number, head, yes, reason, CAST(strftime('%s', 'now') AS INTEGER) - judged_at FROM pr_verdicts")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok(Verdict { folder: r.get(0)?, number: r.get(1)?, head: r.get(2)?, yes: r.get(3)?, reason: r.get(4)?, age: r.get(5)? }))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Saves a verdict, replacing the pull request's last one.
pub fn save_verdict(conn: &Connection, folder: &str, number: i64, head: &str, yes: bool, reason: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO pr_verdicts (folder, number, head, yes, reason, judged_at) VALUES (?1, ?2, ?3, ?4, ?5, CAST(strftime('%s', 'now') AS INTEGER))",
        params![folder, number, head, yes, reason],
    )
    .map(drop)
    .map_err(err)
}

pub fn delete_verdict(conn: &Connection, folder: &str, number: i64) -> Result<(), String> {
    conn.execute("DELETE FROM pr_verdicts WHERE folder = ?1 AND number = ?2", params![folder, number]).map(drop).map_err(err)
}

/// Saves a pull request view, replacing the last one saved for it.
pub fn save_pr_view(conn: &Connection, folder: &str, number: i64, data: &str) -> Result<(), String> {
    conn.execute(
        &format!("INSERT OR REPLACE INTO pr_views (folder, number, data, fetched_at) VALUES (?1, ?2, ?3, {NOW})"),
        params![folder, number, data],
    )
    .map(drop)
    .map_err(err)
}

pub fn pr_view(conn: &Connection, folder: &str, number: i64) -> Result<Option<String>, String> {
    conn.query_row("SELECT data FROM pr_views WHERE folder = ?1 AND number = ?2", params![folder, number], |r| r.get(0)).optional().map_err(err)
}

pub fn delete_pr_view(conn: &Connection, folder: &str, number: i64) -> Result<(), String> {
    conn.execute("DELETE FROM pr_views WHERE folder = ?1 AND number = ?2", params![folder, number]).map(drop).map_err(err)
}

/// A phone that turned on notifications, as the Pair phone dialog lists it: no endpoint or keys.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PushPhone {
    pub id: i64,
    pub label: String,
    pub added_at: String,
}

/// Adds a subscription, or replaces the one with the same endpoint, and any other the same `device` made.
pub fn add_push_subscription(conn: &Connection, endpoint: &str, p256dh: &str, auth: &str, label: &str, device: Option<&str>) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    if let Some(d) = device {
        tx.execute("DELETE FROM push_subscriptions WHERE device = ?1", [d]).map_err(err)?;
    }
    tx.execute(
        &format!("INSERT OR REPLACE INTO push_subscriptions (endpoint, p256dh, auth, label, added_at, device) VALUES (?1, ?2, ?3, ?4, {NOW}, ?5)"),
        params![endpoint, p256dh, auth, label, device],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

pub fn has_push_subscription(conn: &Connection, endpoint: &str) -> Result<bool, String> {
    conn.query_row("SELECT 1 FROM push_subscriptions WHERE endpoint = ?1", [endpoint], |_| Ok(()))
        .optional()
        .map(|r| r.is_some())
        .map_err(err)
}

/// Every subscription as (endpoint, p256dh, auth, label), for sending.
pub fn push_subscriptions(conn: &Connection) -> Result<Vec<(String, String, String, String)>, String> {
    let mut stmt = conn.prepare("SELECT endpoint, p256dh, auth, label FROM push_subscriptions").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Oldest first.
pub fn push_phones(conn: &Connection) -> Result<Vec<PushPhone>, String> {
    let mut stmt = conn.prepare("SELECT rowid, label, added_at FROM push_subscriptions ORDER BY rowid").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(PushPhone { id: r.get(0)?, label: r.get(1)?, added_at: r.get(2)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn remove_push_subscription(conn: &Connection, endpoint: &str) -> Result<(), String> {
    conn.execute("DELETE FROM push_subscriptions WHERE endpoint = ?1", [endpoint]).map(drop).map_err(err)
}

pub fn remove_push_phone(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM push_subscriptions WHERE rowid = ?1", [id]).map(drop).map_err(err)
}

pub fn clear_push_subscriptions(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM push_subscriptions", []).map(drop).map_err(err)
}

/// One piece of work in a project's queue: the user's text and images, and the brief the triager wrote (queue.rs).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct QueueItem {
    pub id: i64,
    pub project_id: String,
    pub position: i64,
    /// `triaging`, `queued`, `hold` (changes being written), `failed` (the triager failed; `error` says why),
    /// `working` (a worker has it), `checks` (its pull request is open and its worker kept while the checks run),
    /// `work_failed` (its worker failed to start or died twice; `error` says why) or
    /// `stopped` (the user ended its worker), or `proposed` (a conversation proposed it; nothing happens until the user
    /// adds or discards it), or `clarify` (the triager found it unclear, and `clarify` holds its questions; or a worker reported `brief wrong`, and `worker_report` holds the report; nothing starts
    /// until a conversation with the user rewrites it and sends it back to triage).
    pub state: String,
    pub text: String,
    pub images: Vec<String>,
    pub description: Option<String>,
    /// A persona's name, or empty for none.
    pub persona: Option<String>,
    pub model: Option<String>,
    pub model_reason: Option<String>,
    /// `paper cut`, `small`, `large` or `x-large`.
    pub size: Option<String>,
    /// The running items whose briefs change the same part of a file as this queued item's, worked out when the list
    /// is read (queue.rs `fill_overlaps`); never stored. The table's `overlaps` column is no longer used.
    pub overlaps: Vec<i64>,
    /// The change the user asked for, while the triager rewrites the brief.
    pub note: Option<String>,
    pub triager_session_id: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// While working: the worker's tmux pane, its Claude Code session, and the branch and working tree it was given.
    pub worker_pane: Option<String>,
    pub worker_session_id: Option<String>,
    pub branch: Option<String>,
    pub worktree: Option<String>,
    pub attempts: i64,
    /// The report of a worker that stopped without finishing, while the triager rewrites the brief from it.
    pub worker_report: Option<String>,
    /// `merged`, `checks`, `conflict`, `change` or `deklonk` for an item Harness added for a pull request; None for the user's.
    pub kind: Option<String>,
    /// The item's pull request, from its worker's `done` report or the event that added it, and the folder `gh` reads
    /// it in.
    pub pr_number: Option<i64>,
    pub pr_url: Option<String>,
    pub pr_folder: Option<String>,
    /// The head commit whose failed checks were last sent to the worker, so each failure is sent once.
    pub checks_head: Option<String>,
    /// The failed checks a new worker is to fix, when the kept worker's pane had gone.
    pub pr_failure: Option<String>,
    /// `bug`, `feature` or `chore`, from the triager (always `chore` for an item a conversation added); None for items triaged before it said.
    pub category: Option<String>,
    /// The first line of the conversation that added the item without the user; None for every other item.
    pub added_by: Option<String>,
    /// Starts only in the night window and when no other item is waiting or running in any project (queue.rs `to_start`).
    pub overnight: bool,
    /// The user paused it: it does not start until resumed, and items below it start as usual (queue.rs `to_start`).
    pub paused: bool,
    /// While its worker's pane runs: the worker's number, shown on its robot; None otherwise and for conversations.
    pub agent_number: Option<i64>,
    /// The working tree Harness took from its idle worker for a waiting item; None while it has one, or never lost one.
    pub taken_tree: Option<String>,
    /// The name of its agent (`name_agent`), shown in its robot's tooltip; None until one starts.
    pub agent_name: Option<String>,
    /// Its pull request waits for the user: Harness never merges it by itself (queue.rs `merges_itself`), and the
    /// judge gives it no verdict. Set on the items overnight.rs adds.
    pub no_automerge: bool,
    /// The model it was added with, which triage keeps (`finish_triage`); None lets the triager choose.
    pub fixed_model: Option<String>,
    /// The triager judged its pull request safe to merge without a person reading it, once deklonked and green, and
    /// `automerge_reason` says why. Shown as a 🔥; nothing merges on it yet.
    pub automerge: bool,
    pub automerge_reason: Option<String>,
    /// For a `merged` item, every pull request it cleans up after (queue.rs `add_finishing`); empty for other items
    /// and for `merged` items added before this, which cover `pr_number` only.
    pub merged_prs: Vec<MergedPr>,
    /// When the item left the queue (`archive_queue_item`); None while it is live.
    pub archived_at: Option<String>,
    /// Whether the user discarded it rather than it finishing or failing.
    pub deleted: bool,
    /// The project's quality mode when it was archived: production or prototype.
    pub mode: Option<String>,
    /// The first item of the chain that spawned this one (its own id if nothing did), the item that spawned it,
    /// whether before or after that item's pull request (`before_pr`, `follow_up`), and how (see `set_spawn`).
    pub group_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub spawn_type: Option<String>,
    pub spawn_kind: Option<String>,
    /// `json` while its agent runs as `claude -p` (agent.rs), `terminal` while in tmux; None when nothing runs.
    pub agent_kind: Option<String>,
    /// Its JSON agent's folder name, also while it was handed to a terminal ("Back to JSON" resumes it).
    pub agent_folder: Option<String>,
    /// A name of three or four words from the triager, like "add per-day charts"; its branch is made from it.
    pub name: Option<String>,
    /// An agent wrote the item's text (a conversation, a worker, the orchestrator, or Harness for a pull request), so
    /// triage keeps it as the description.
    pub agent_written: bool,
    /// Why it waits for a working tree: "all 4 are in use: …" or "the disk is too full: …" (git.rs `take_slot`).
    pub waiting: Option<String>,
    /// When it started waiting (Unix seconds); the oldest waiter is served first.
    pub waiting_since: Option<i64>,
    /// While triaging, the triager's newest step (`list_queue`); while a worker or conversation runs, what its newest tool call does (`sessions::last_intent`, `list_all_queue`).
    pub step: Option<String>,
    /// A queued item whose worker "do it now" is starting (queue.rs `force_start`); false once it runs or waits for a
    /// working tree.
    pub starting: bool,
    /// While a worker or conversation runs, whether its agent is mid-turn, and whether its last turn asks the user
    /// something (`list_all_queue`).
    pub agent_working: bool,
    pub agent_asking: bool,
    /// While a worker or conversation runs, why its agent has stopped until the user acts (`sessions::blocked_reason`,
    /// `list_all_queue`); None while it works, or while Harness can move it off a usage limit.
    pub agent_blocked: Option<String>,
    /// Its unanswered AskUserQuestion, for the agent pane's question card (`list_all_queue`).
    pub agent_asked: Option<crate::sessions::Asked>,
    /// The tokens its context holds, from its last turn (`list_all_queue`).
    pub agent_tokens: Option<u64>,
    /// The size of its context window in tokens, as Claude Code last reported it (`usage::context_window`).
    pub agent_context_window: Option<u64>,
    /// The addresses of what its agent left running in the background for the user to look at (`sessions::turn`,
    /// `list_all_queue`).
    pub agent_previews: Vec<String>,
    /// The live deklonk item this item's pull request waits for before it may merge (`list_all_queue`).
    pub deklonk: Option<i64>,
    /// The triager's questions while the item is in `clarify`; empty otherwise.
    pub clarify: Vec<crate::sessions::Ask>,
}

const QUEUE_COLUMNS: &str = "id, project_id, position, state, text, images, description, persona, model, model_reason, size, overlaps, note, triager_session_id, error, created_at, updated_at, worker_pane, worker_session_id, branch, worktree, attempts, worker_report, kind, pr_number, pr_url, pr_folder, checks_head, pr_failure, category, added_by, overnight, merged_prs, archived_at, deleted, mode, group_id, parent_id, spawn_type, spawn_kind, agent_kind, agent_folder, name, agent_written, waiting, waiting_since, clarify, paused, agent_number, taken_tree, agent_name, no_automerge, fixed_model, automerge, automerge_reason";

/// Reads the columns in `QUEUE_COLUMNS` order, so a row with a bad column fails on the first one.
fn to_queue_item(r: &Row) -> rusqlite::Result<QueueItem> {
    let mut item = QueueItem::default();
    read_request(r, &mut item)?;
    read_triage(r, &mut item)?;
    read_worker(r, &mut item)?;
    read_pull_request(r, &mut item)?;
    read_archive(r, &mut item)?;
    read_lineage(r, &mut item)?;
    read_status(r, &mut item)?;
    read_automerge(r, &mut item)?;
    Ok(item)
}

/// Columns 0 to 5: what the user asked for, and where it sits in the queue.
fn read_request(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.id = r.get(0)?;
    item.project_id = r.get(1)?;
    item.position = r.get(2)?;
    item.state = r.get(3)?;
    item.text = r.get(4)?;
    item.images = serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default();
    Ok(())
}

/// Columns 6 to 14: the brief and choices the triager wrote. Column 11, `overlaps`, is no longer read.
fn read_triage(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.description = r.get(6)?;
    item.persona = r.get(7)?;
    item.model = r.get(8)?;
    item.model_reason = r.get(9)?;
    item.size = r.get(10)?;
    item.note = r.get(12)?;
    item.triager_session_id = r.get(13)?;
    item.error = r.get(14)?;
    Ok(())
}

/// Columns 15 to 22: the item's times and the worker it was given.
fn read_worker(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.created_at = r.get(15)?;
    item.updated_at = r.get(16)?;
    item.worker_pane = r.get(17)?;
    item.worker_session_id = r.get(18)?;
    item.branch = r.get(19)?;
    item.worktree = r.get(20)?;
    item.attempts = r.get(21)?;
    item.worker_report = r.get(22)?;
    Ok(())
}

/// Columns 23 to 30: the item's pull request, its category, and the conversation that added it.
fn read_pull_request(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.kind = r.get(23)?;
    item.pr_number = r.get(24)?;
    item.pr_url = r.get(25)?;
    item.pr_folder = r.get(26)?;
    item.checks_head = r.get(27)?;
    item.pr_failure = r.get(28)?;
    item.category = r.get(29)?;
    item.added_by = r.get(30)?;
    Ok(())
}

/// Columns 31 to 35: the overnight switch, the pull requests it cleans up after, and whether and how it left the queue.
fn read_archive(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.overnight = r.get(31)?;
    item.merged_prs = r.get::<_, Option<String>>(32)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    item.archived_at = r.get(33)?;
    item.deleted = r.get(34)?;
    item.mode = r.get(35)?;
    Ok(())
}

/// Columns 36 to 42: the group and parent it was spawned from, its agent, and its name.
fn read_lineage(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.group_id = r.get(36)?;
    item.parent_id = r.get(37)?;
    item.spawn_type = r.get(38)?;
    item.spawn_kind = r.get(39)?;
    item.agent_kind = r.get(40)?;
    item.agent_folder = r.get(41)?;
    item.name = r.get(42)?;
    Ok(())
}

/// Columns 43 to 52: who wrote it, why it waits, the triager's open questions, its pause and worker number, the
/// working tree taken from it, its agent's name, and what was fixed when it was added.
fn read_status(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.agent_written = r.get(43)?;
    item.waiting = r.get(44)?;
    item.waiting_since = r.get(45)?;
    item.clarify = r.get::<_, Option<String>>(46)?.and_then(|s| serde_json::from_str(&s).ok()).map(|v| crate::sessions::Ask::list(&v)).unwrap_or_default();
    item.paused = r.get(47)?;
    item.agent_number = r.get(48)?;
    item.taken_tree = r.get(49)?;
    item.agent_name = r.get(50)?;
    item.no_automerge = r.get(51)?;
    item.fixed_model = r.get(52)?;
    Ok(())
}

/// Columns 53 and 54: whether the triager judged it safe to merge by itself, and why.
fn read_automerge(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.automerge = r.get(53)?;
    item.automerge_reason = r.get(54)?;
    Ok(())
}

/// A project's queue in order, without its conversations (`talking`), which are not queue work.
pub fn queue_items(conn: &Connection, project: &str) -> Result<Vec<QueueItem>, String> {
    let sql = format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE project_id = ?1 AND state <> 'talking' AND archived_at IS NULL ORDER BY position");
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let items = stmt.query_map([project], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

pub fn queue_item(conn: &Connection, id: i64) -> Result<QueueItem, String> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1 AND archived_at IS NULL"), [id], to_queue_item)
        .optional()
        .map_err(err)?
        .ok_or_else(|| "This item is no longer in the queue.".to_string())
}

/// An archived item, as the archive opens it.
pub fn archived_item(conn: &Connection, id: i64) -> Result<QueueItem, String> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1 AND archived_at IS NOT NULL"), [id], to_queue_item)
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That item is not in the archive.".to_string())
}

/// Adds an item at the bottom of the project's queue, triaging under `triager_session_id`.
pub fn add_queue_item(conn: &Connection, project: &str, text: &str, images: &[String], triager_session_id: &str, agent_written: bool) -> Result<QueueItem, String> {
    let images = serde_json::to_string(images).map_err(|e| e.to_string())?;
    let sql = format!(
        "INSERT INTO queue_items (project_id, position, state, text, images, triager_session_id, agent_written, created_at, updated_at)
         VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, ?3, ?4, ?5, {NOW}, {NOW})
         RETURNING {QUEUE_COLUMNS}"
    );
    conn.query_row(&sql, params![project, text, images, triager_session_id, agent_written], to_queue_item).map_err(err)
}

/// Adds an item a conversation proposed, at the bottom of the project's queue: state `proposed`, which nothing starts
/// until the user confirms it (`confirm_queue_item`). Returns its number.
pub fn add_proposed_queue_item(conn: &Connection, project: &str, text: &str) -> Result<i64, String> {
    conn.query_row(
        &format!(
            "INSERT INTO queue_items (project_id, position, state, text, images, agent_written, created_at, updated_at)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'proposed', ?2, '[]', 1, {NOW}, {NOW})
             RETURNING id"
        ),
        params![project, text],
        |r| r.get(0),
    )
    .map_err(err)
}

/// The conversation running in tmux pane `pane`, if one does: its project, the model Harness started it on, and its
/// first line.
pub fn talking_conversation(conn: &Connection, pane: &str) -> Result<Option<(String, Option<String>, String)>, String> {
    conn.query_row("SELECT project_id, model, text FROM queue_items WHERE state = 'talking' AND worker_pane = ?1 AND archived_at IS NULL", [pane], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?.lines().next().unwrap_or("").chars().take(120).collect()))
    })
    .optional()
    .map_err(err)
}

/// The conversation or queue worker running in tmux pane `pane`, if one does: its project, the model Harness started
/// it on, and its first line. For `harness queue cleanup` only; `harness queue add` stays with `talking_conversation`.
pub fn cleanup_caller(conn: &Connection, pane: &str) -> Result<Option<(String, Option<String>, String)>, String> {
    conn.query_row("SELECT project_id, model, text FROM queue_items WHERE state IN ('talking', 'working') AND worker_pane = ?1 AND archived_at IS NULL", [pane], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?.lines().next().unwrap_or("").chars().take(120).collect()))
    })
    .optional()
    .map_err(err)
}

/// Adds a cleanup item a conversation or a queue worker queued without the user, at the bottom of the project's queue: a chore, Triaging
/// with no triager yet, which the app's queue loop starts (queue.rs `step`). Returns its number.
pub fn add_cleanup_item(conn: &Connection, project: &str, text: &str, added_by: &str) -> Result<i64, String> {
    conn.query_row(
        &format!(
            "INSERT INTO queue_items (project_id, position, state, text, images, category, added_by, agent_written, created_at, updated_at)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, '[]', 'chore', ?3, 1, {NOW}, {NOW})
             RETURNING id"
        ),
        params![project, text, added_by],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Adds an item Harness wrote itself (overnight.rs) at the bottom of the project's queue, with its "add" event: Triaging
/// with no triager yet, which the queue loop starts (queue.rs `step`). Its pull request never merges by itself, and
/// `model`, when given, outlasts triage. Returns its number.
pub fn add_harness_item(conn: &Connection, project: &str, text: &str, model: Option<&str>) -> Result<i64, String> {
    let id = conn
        .query_row(
            &format!(
                "INSERT INTO queue_items (project_id, position, state, text, images, agent_written, no_automerge, fixed_model, created_at, updated_at)
                 VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, '[]', 1, 1, ?3, {NOW}, {NOW})
                 RETURNING id"
            ),
            params![project, text, model],
            |r| r.get(0),
        )
        .map_err(err)?;
    add_event(conn, id, "action", Some("add"))?;
    Ok(id)
}

/// Whether the first item that opened pull request `number` in `folder` (`item_for_pr`) must not merge by itself.
pub fn pr_waits_for_user(conn: &Connection, folder: &str, number: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT COALESCE((SELECT no_automerge FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2 ORDER BY id LIMIT 1), 0)",
        params![folder, number],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Items in Triaging with no triager: cleanup items a conversation added while the app could not start one.
pub fn untriaged(conn: &Connection) -> Result<Vec<i64>, String> {
    let mut stmt = conn.prepare("SELECT id FROM queue_items WHERE state = 'triaging' AND triager_session_id IS NULL AND archived_at IS NULL ORDER BY id").map_err(err)?;
    let ids = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    ids
}

/// Moves a proposed item to Triaging under `triager_session_id`; refused for an item in any other state.
pub fn confirm_proposed(conn: &Connection, id: i64, triager_session_id: &str) -> Result<(), String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET state = 'triaging', triager_session_id = ?2, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'proposed'"),
            params![id, triager_session_id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("This item is no longer waiting to be added.".into());
    }
    Ok(())
}

/// Adds a conversation: a row of kind `conversation`, in state `talking`, outside the queue and its limit.
pub fn add_conversation(conn: &Connection, project: &str, text: &str, images: &[String], persona: &str) -> Result<QueueItem, String> {
    let images = serde_json::to_string(images).map_err(|e| e.to_string())?;
    let sql = format!(
        "INSERT INTO queue_items (project_id, position, state, kind, text, images, persona, created_at, updated_at)
         VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'talking', 'conversation', ?2, ?3, ?4, {NOW}, {NOW})
         RETURNING {QUEUE_COLUMNS}"
    );
    conn.query_row(&sql, params![project, text, images, persona], to_queue_item).map_err(err)
}

/// Records the pane and session a conversation runs in; false when the conversation has ended meanwhile.
pub fn set_talking(conn: &Connection, id: i64, pane: &str, session_id: &str, model: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET worker_pane = ?2, worker_session_id = ?3, model = ?4, agent_kind = CASE WHEN ?2 LIKE 'json:%' THEN 'json' ELSE 'terminal' END,
                    agent_folder = CASE WHEN ?2 LIKE 'json:%' THEN substr(?2, 6) END, updated_at = {NOW} WHERE id = ?1 AND state = 'talking'"),
            params![id, pane, session_id, model],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Archives an item: it leaves the queue but keeps its row, with the time, `deleted` (the user discarded it), and
/// the project's quality mode. Item numbers are therefore never reused. Does nothing to an item already archived.
pub fn archive_queue_item(conn: &Connection, id: i64, deleted: bool) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET archived_at = {NOW}, deleted = ?2, agent_number = NULL, updated_at = {NOW},
                mode = CASE WHEN (SELECT value FROM settings WHERE key = 'project_production:' || project_id) = '1'
                    THEN 'production' ELSE 'prototype' END
             WHERE id = ?1 AND archived_at IS NULL"
        ),
        params![id, deleted],
    )
    .map(|_| ())
    .map_err(err)
}

/// An archived item with the times worked out from its events.
#[derive(Serialize)]
pub struct Archived {
    #[serde(flatten)]
    pub item: QueueItem,
    pub times: Times,
    /// On a group's first item: how many items the group spawned, by spawn type (`before_pr`, `follow_up`).
    pub spawned: std::collections::BTreeMap<String, i64>,
    pub usage: ItemUsage,
    /// `times` and `usage` as the archive shows them (`times_line`, `usage_line`).
    pub times_line: String,
    pub usage_line: String,
    /// On a group's first item: the lines for the group's items in this list added together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_times_line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_usage_line: Option<String>,
}

/// Which of a project's archived items `archived_queue_items` returns: `limit` of them from `offset`, newest first,
/// only those whose title contains `search` ignoring case, and with `until_id` at least every item down to that one.
pub struct ArchivePage<'a> {
    pub offset: usize,
    pub limit: usize,
    pub search: Option<&'a str>,
    pub until_id: Option<i64>,
}

impl ArchivePage<'_> {
    /// Every archived item.
    pub const ALL: ArchivePage<'static> = ArchivePage { offset: 0, limit: usize::MAX, search: None, until_id: None };
}

/// An item's title as the queue shows it (`itemTitle` in util.tsx): its description, else its text's first line.
pub fn item_title<'a>(description: Option<&'a str>, text: &'a str) -> &'a str {
    [description.unwrap_or_default(), text.split('\n').next().unwrap_or_default()].into_iter().find(|t| !t.is_empty()).unwrap_or("Images only")
}

/// A project's archived items and conversations, newest first; discarded ones only with `deleted`; the ones `page` picks.
/// The search runs in Rust, not SQL: SQLite's `lower` folds only ASCII letters, and `LIKE` reads `%` and `_` as wildcards.
/// With a page, a group's lines (`add_group_lines`) add up only the group's items on that page.
pub fn archived_queue_items(conn: &Connection, project: &str, deleted: bool, page: &ArchivePage) -> Result<Vec<Archived>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, description, text FROM queue_items WHERE project_id = ?1 AND archived_at IS NOT NULL AND (?2 OR deleted = 0)
             ORDER BY archived_at DESC, id DESC",
        )
        .map_err(err)?;
    let search = page.search.filter(|s| !s.is_empty()).map(str::to_lowercase);
    let ids: Vec<i64> = stmt
        .query_map(params![project, deleted], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?
        .into_iter()
        .filter(|(_, d, t)| search.as_ref().is_none_or(|s| item_title(d.as_deref(), t).to_lowercase().contains(s.as_str())))
        .map(|(id, ..)| id)
        .collect();
    let until = page.until_id.and_then(|u| ids.iter().position(|&id| id == u)).map_or(0, |n| (n + 1).saturating_sub(page.offset));
    let mut row = conn.prepare(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1")).map_err(err)?;
    let items: Vec<QueueItem> = ids
        .iter()
        .skip(page.offset)
        .take(page.limit.max(until))
        .map(|&id| row.query_row([id], to_queue_item).map_err(err))
        .collect::<Result<_, _>>()?;
    let mut events = conn
        .prepare(
            "SELECT kind, detail, unixepoch(at, 'subsec'),
                CASE WHEN kind = 'checks_run' THEN unixepoch(json_extract(detail, '$.started')) END,
                CASE WHEN kind = 'checks_run' THEN unixepoch(json_extract(detail, '$.finished')) END
             FROM queue_events WHERE item_id = ?1 ORDER BY at, rowid",
        )
        .map_err(err)?;
    let now: f64 = conn.query_row("SELECT unixepoch('now', 'subsec')", [], |r| r.get(0)).map_err(err)?;
    let counts = spawn_counts(conn, project)?;
    let mut list = items
        .into_iter()
        .map(|item| {
            let list: Vec<Event> = events.query_map([item.id], |r| Ok(Event { kind: r.get(0)?, detail: r.get(1)?, at: r.get(2)?, started: r.get(3)?, finished: r.get(4)? })).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
            let spawned = counts.iter().filter(|(g, ..)| Some(*g) == item.group_id && *g == item.id).map(|(_, t, n)| (t.clone(), *n)).collect();
            let (times, usage) = (times(&list, now), item_usage(conn, item.id)?);
            let (times_line, usage_line) = (times_line(&times), usage_line(&usage));
            Ok(Archived { times, spawned, usage, times_line, usage_line, group_times_line: None, group_usage_line: None, item })
        })
        .collect::<Result<Vec<_>, String>>()?;
    add_group_lines(&mut list);
    Ok(list)
}

/// Gives each group's first item (lowest id, as the archive lists it) the lines for the group's items added together.
fn add_group_lines(list: &mut [Archived]) {
    let key = |a: &Archived| a.item.group_id.unwrap_or(a.item.id);
    let mut groups: std::collections::BTreeMap<i64, Vec<usize>> = std::collections::BTreeMap::new();
    for (n, a) in list.iter().enumerate() {
        groups.entry(key(a)).or_default().push(n);
    }
    for mut g in groups.into_values().filter(|g| g.len() > 1) {
        g.sort_by_key(|&n| list[n].item.id);
        let times = sum_times(g.iter().map(|&n| &list[n].times));
        let usage = sum_usage(g.iter().map(|&n| &list[n].usage));
        let head = &mut list[g[0]];
        head.group_times_line = Some(times_line(&times));
        head.group_usage_line = Some(usage_line(&usage));
    }
}

/// The times of a group's items added together.
fn sum_times<'a>(ts: impl Iterator<Item = &'a Times>) -> Times {
    let mut s = Times::default();
    for t in ts {
        s.total += t.total;
        s.queued += t.queued;
        s.working += t.working;
        s.waiting += t.waiting;
        s.conflict += t.conflict;
        s.questions.extend(&t.questions);
        s.checks += t.checks;
        s.checks_runs += t.checks_runs;
        s.checks_failed += t.checks_failed;
        s.fixing += t.fixing;
        for (k, n) in &t.touches {
            *s.touches.entry(k.clone()).or_default() += n;
        }
    }
    s
}

/// The usage of a group's items added together; each model once, in the order first seen.
fn sum_usage<'a>(us: impl Iterator<Item = &'a ItemUsage>) -> ItemUsage {
    let mut s = ItemUsage::default();
    for u in us {
        for m in u.models.iter().filter(|m| !s.models.contains(m)).collect::<Vec<_>>() {
            s.models.push(m.clone());
        }
        s.input += u.input;
        s.output += u.output;
        s.cache_read += u.cache_read;
        s.cache_write += u.cache_write;
        s.agent_secs += u.agent_secs;
        s.sessions += u.sessions;
    }
    s
}

/// `n` and the noun for it: 1 run, 2 runs.
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A count of tokens as a short number: 950, 12k, 3.4M.
fn tokens(n: i64) -> String {
    match n {
        ..1000 => n.to_string(),
        1000..1_000_000 => format!("{}k", (n as f64 / 1000.0).round() as i64),
        _ => {
            let m = n as f64 / 1e6;
            // A tie (1.25, 1.75) rounds up, as JavaScript's toFixed does; `{:.1}` alone rounds it to even.
            let tie = (m * 4.0).fract() == 0.0;
            format!("{:.1}M", if tie { (m * 10.0).round() / 10.0 } else { m })
        }
    }
}

/// A number of seconds as a short span: 40 s, 12 min, 3 h 5 min, 2 d 3 h.
fn span(s: f64) -> String {
    let m = (s / 60.0).round() as i64;
    if s < 60.0 {
        return format!("{} s", s.round() as i64);
    }
    if m < 60 {
        return format!("{m} min");
    }
    if m < 24 * 60 {
        return if m % 60 > 0 { format!("{} h {} min", m / 60, m % 60) } else { format!("{} h", m / 60) };
    }
    let h = (m as f64 / 60.0).round() as i64;
    if h % 24 > 0 { format!("{} d {} h", h / 24, h % 24) } else { format!("{} d", h / 24) }
}

/// The parts of an item's times that are not zero, as one line.
pub fn times_line(t: &Times) -> String {
    let parts = [
        Some(format!("total {}", span(t.total))),
        format_nonzero_span("queued", t.queued),
        format_nonzero_span("working", t.working),
        format_nonzero_span("waiting for you", t.waiting),
        format_questions(&t.questions),
        format_nonzero_span("in conflict", t.conflict),
        format_checks(t),
        format_nonzero_span("fixing checks", t.fixing),
        format_actions(&t.touches),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// `label` and the span of `secs`, unless `secs` is zero.
fn format_nonzero_span(label: &str, secs: f64) -> Option<String> {
    (secs != 0.0).then(|| format!("{label} {}", span(secs)))
}

/// How many questions, and the span of each: `2 questions (30 s, 10 min)`; none without questions.
fn format_questions(questions: &[f64]) -> Option<String> {
    let each: Vec<String> = questions.iter().map(|&q| span(q)).collect();
    (!each.is_empty()).then(|| format!("{} ({})", plural(each.len(), "question", "questions"), each.join(", ")))
}

/// The GitHub Actions time over its runs, and how many failed; none without runs.
fn format_checks(t: &Times) -> Option<String> {
    let runs = plural(t.checks_runs as usize, "run", "runs");
    let failed = if t.checks_failed != 0 { format!(", {} failed", t.checks_failed) } else { String::new() };
    (t.checks_runs != 0).then(|| format!("checks {} over {runs}{failed}", span(t.checks)))
}

/// The user's actions by kind, `your actions: add 1, merge 1`; none without actions.
fn format_actions(touches: &std::collections::BTreeMap<String, i64>) -> Option<String> {
    let each: Vec<String> = touches.iter().map(|(k, n)| format!("{k} {n}")).collect();
    (!each.is_empty()).then(|| format!("your actions: {}", each.join(", ")))
}

/// What an item or group used, as one line; empty when nothing was recorded.
pub fn usage_line(u: &ItemUsage) -> String {
    if u.sessions == 0 {
        return String::new();
    }
    let t = format!("tokens in {}, out {}, cache read {}, cache write {}", tokens(u.input), tokens(u.output), tokens(u.cache_read), tokens(u.cache_write));
    let parts = [u.models.join(", "), format!("agent {} over {}", span(u.agent_secs), plural(u.sessions as usize, "session", "sessions")), t];
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Records a touch point on item `id`; see the `queue_events` table.
pub fn add_event(conn: &Connection, id: i64, kind: &str, detail: Option<&str>) -> Result<(), String> {
    conn.execute(&format!("INSERT INTO queue_events VALUES (?1, {NOW}, ?2, ?3)"), params![id, kind, detail]).map(|_| ()).map_err(err)
}

/// Sets item `id`'s title (the short description the queue shows) and records the old one in its history.
pub fn rename_queue_item(conn: &Connection, id: i64, name: &str) -> Result<(), String> {
    let item = queue_item(conn, id)?;
    let old = item.description.filter(|d| !d.trim().is_empty()).unwrap_or_else(|| item.text.lines().next().unwrap_or_default().to_string());
    conn.execute(&format!("UPDATE queue_items SET description = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, name]).map_err(err)?;
    add_event(conn, id, "renamed", Some(&old))
}

/// A message waiting to be posted into item `item_id`'s agent: one `harness message` left for a conversation, or, with
/// `harness`, one Harness wrote itself (queue.rs `announce_commands`).
#[derive(Debug, PartialEq)]
pub struct PendingMessage {
    pub id: i64,
    pub item_id: i64,
    pub text: String,
    pub harness: bool,
}

/// Leaves `text` for item `item_id`'s agent, for the app to post into it, as Harness's own with `harness`; returns the
/// row's id.
pub fn add_pending_message(conn: &Connection, item_id: i64, text: &str, harness: bool) -> Result<i64, String> {
    conn.execute(
        &format!("INSERT INTO pending_messages (item_id, text, harness, created_at) VALUES (?1, ?2, ?3, {NOW})"),
        params![item_id, text, harness],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

/// Every message waiting to be posted, oldest first.
pub fn pending_messages(conn: &Connection) -> Result<Vec<PendingMessage>, String> {
    let mut stmt = conn.prepare("SELECT id, item_id, text, harness FROM pending_messages ORDER BY id").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(PendingMessage { id: r.get(0)?, item_id: r.get(1)?, text: r.get(2)?, harness: r.get(3)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Deletes pending message `id`, once it is posted or its conversation has ended.
pub fn remove_pending_message(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM pending_messages WHERE id = ?1", [id]).map(drop).map_err(err)
}

/// Adds a note to item `id`'s history; `updated_at` moves so an open item reloads its history.
pub fn add_queue_note(conn: &Connection, id: i64, text: &str) -> Result<(), String> {
    add_event(conn, id, "note", Some(text))?;
    touch_queue_item(conn, id)
}

/// Moves item `id`'s `updated_at` to now, so an open item reloads what is kept outside the database, such as its brief.
pub fn touch_queue_item(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET updated_at = {NOW} WHERE id = ?1"), [id]).map(|_| ()).map_err(err)
}

/// One entry in an item's history: a note, or a rename with the title it had before.
#[derive(Serialize)]
pub struct HistoryEntry {
    pub at: String,
    pub kind: String,
    pub text: String,
}

/// Item `id`'s notes and renames, oldest first.
pub fn queue_history(conn: &Connection, id: i64) -> Result<Vec<HistoryEntry>, String> {
    let mut stmt = conn
        .prepare("SELECT at, kind, COALESCE(detail, '') FROM queue_events WHERE item_id = ?1 AND kind IN ('note', 'renamed') ORDER BY at, rowid")
        .map_err(err)?;
    let rows = stmt.query_map([id], |r| Ok(HistoryEntry { at: r.get(0)?, kind: r.get(1)?, text: r.get(2)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The newest of item `id`'s events whose kind is one of `kinds`.
pub fn last_event(conn: &Connection, id: i64, kinds: &[&str]) -> Result<Option<String>, String> {
    let kinds = serde_json::to_string(kinds).map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT kind FROM queue_events WHERE item_id = ?1 AND kind IN (SELECT value FROM json_each(?2)) ORDER BY at DESC, rowid DESC LIMIT 1",
        params![id, kinds],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Saves what session `session` of item `id`, in `role` (triager, worker or conversation), used so far, over what an
/// earlier save of it recorded.
pub fn save_usage(conn: &Connection, id: i64, role: &str, session: &str, u: &crate::sessions::Usage) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let attempt: i64 = tx
        .query_row(
            "SELECT COALESCE((SELECT attempt FROM queue_usage WHERE item_id = ?1 AND role = ?2 AND session = ?3),
                (SELECT COUNT(*) + 1 FROM queue_usage WHERE item_id = ?1 AND role = ?2))",
            params![id, role, session],
            |r| r.get(0),
        )
        .map_err(err)?;
    let [input, output, cache_read, cache_write] = u.tokens.map(|t| t as i64);
    tx.execute(
        "INSERT OR REPLACE INTO queue_usage VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![id, role, attempt, session, u.model, input, output, cache_read, cache_write, u.agent_secs],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM queue_tool_calls WHERE item_id = ?1 AND role = ?2 AND attempt = ?3", params![id, role, attempt]).map_err(err)?;
    for ((tool, program), calls) in &u.tools {
        tx.execute("INSERT INTO queue_tool_calls VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, role, attempt, tool, program, calls]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// An item's usage summed over its sessions; `models` lists each model it ran on once.
#[derive(Serialize, Default)]
pub struct ItemUsage {
    pub models: Vec<String>,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub agent_secs: f64,
    pub sessions: i64,
}

fn item_usage(conn: &Connection, id: i64) -> Result<ItemUsage, String> {
    conn.query_row(
        "SELECT COALESCE(json_group_array(DISTINCT model) FILTER (WHERE model IS NOT NULL), '[]'), TOTAL(input), TOTAL(output),
            TOTAL(cache_read), TOTAL(cache_write), TOTAL(agent_secs), COUNT(*) FROM queue_usage WHERE item_id = ?1",
        [id],
        |r| {
            Ok(ItemUsage {
                models: serde_json::from_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                input: r.get::<_, f64>(1)? as i64,
                output: r.get::<_, f64>(2)? as i64,
                cache_read: r.get::<_, f64>(3)? as i64,
                cache_write: r.get::<_, f64>(4)? as i64,
                agent_secs: r.get(5)?,
                sessions: r.get(6)?,
            })
        },
    )
    .map_err(err)
}

/// One row of the tool-frequency table: a tool (and, for Bash, the program), its calls, and on how many items.
#[derive(Serialize, Debug, PartialEq)]
pub struct ToolCount {
    pub tool: String,
    pub program: String,
    pub calls: i64,
    pub items: i64,
}

/// Tool calls by the project's archived items, most called first; `mode`, `model` (of the session that made them) and
/// the archive dates `from` and `to` (`YYYY-MM-DD`, inclusive) narrow it when given.
pub fn tool_counts(conn: &Connection, project: &str, mode: Option<&str>, model: Option<&str>, from: Option<&str>, to: Option<&str>) -> Result<Vec<ToolCount>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.tool, t.program, SUM(t.calls), COUNT(DISTINCT t.item_id)
             FROM queue_tool_calls t
             JOIN queue_items i ON i.id = t.item_id
             LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
             WHERE i.project_id = ?1 AND i.archived_at IS NOT NULL AND i.deleted = 0
               AND (?2 IS NULL OR i.mode = ?2) AND (?3 IS NULL OR u.model = ?3)
               AND (?4 IS NULL OR date(i.archived_at) >= ?4) AND (?5 IS NULL OR date(i.archived_at) <= ?5)
             GROUP BY t.tool, t.program ORDER BY SUM(t.calls) DESC, t.tool, t.program",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map(params![project, mode, model, from, to], |r| Ok(ToolCount { tool: r.get(0)?, program: r.get(1)?, calls: r.get(2)?, items: r.get(3)? }))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    rows
}

/// What the Metrics pane narrows a project's archive by; each is ignored when None. `from` and `to` are archive dates
/// (`YYYY-MM-DD`, inclusive), `mode` production or prototype, `model` a model one of the item's sessions ran on, and
/// `kind` `items` or `conversations`.
#[derive(Deserialize, Default)]
pub struct MetricFilters {
    pub from: Option<String>,
    pub to: Option<String>,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub kind: Option<String>,
}

/// The archived items the filters keep (`sel`), and of those the ones not discarded (`kept`), which the figures cover.
const METRIC_SEL: &str = "WITH sel AS (SELECT i.id, i.deleted, i.kind FROM queue_items i
        WHERE i.project_id = :project AND i.archived_at IS NOT NULL
          AND (:from IS NULL OR date(i.archived_at) >= :from) AND (:to IS NULL OR date(i.archived_at) <= :to)
          AND (:mode IS NULL OR i.mode = :mode)
          AND (:model IS NULL OR EXISTS (SELECT 1 FROM queue_usage u WHERE u.item_id = i.id AND u.model = :model))
          AND (:kind IS NULL OR (i.kind IS 'conversation') = (:kind = 'conversations'))),
    kept AS (SELECT id FROM sel WHERE deleted = 0) ";

/// Runs `sql` after `METRIC_SEL` with the filters bound, and `:arg` when given.
fn metric_rows<T>(conn: &Connection, project: &str, f: &MetricFilters, sql: &str, arg: Option<&str>, map: impl FnMut(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>, String> {
    let mut stmt = conn.prepare(&format!("{METRIC_SEL}{sql}")).map_err(err)?;
    let mut p: Vec<(&str, &dyn rusqlite::ToSql)> = vec![(":project", &project), (":from", &f.from), (":to", &f.to), (":mode", &f.mode), (":model", &f.model), (":kind", &f.kind)];
    if let Some(a) = &arg {
        p.push((":arg", a));
    }
    let rows = stmt.query_map(p.as_slice(), map).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    rows
}

/// One model's tokens over the figures' items.
#[derive(Serialize, Debug, PartialEq)]
pub struct ModelTokens {
    pub model: String,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
}

/// A user action on the items, by kind: how many times, and on how many items.
#[derive(Serialize, Debug, PartialEq)]
pub struct TouchCount {
    pub kind: String,
    pub count: i64,
    pub items: i64,
}

/// A project's archive in figures (`project_metrics`). Every figure but `discarded` covers the `items` items and
/// conversations kept by the filters and not discarded; averages are a figure over `items`.
#[derive(Serialize, Default, Debug)]
pub struct Metrics {
    pub items: i64,
    pub finished: i64,
    pub discarded: i64,
    pub conversations: i64,
    /// Seconds summed over the items, by figure (`time_figures`).
    pub times: std::collections::BTreeMap<String, f64>,
    /// Each figure of `times` as the Times chart shows it: the sum, and the sum over `items`.
    pub time_texts: std::collections::BTreeMap<String, String>,
    pub touches: Vec<TouchCount>,
    pub tokens: Vec<ModelTokens>,
    pub tools: Vec<ToolCount>,
    /// Items spawned, by spawn type (`before_pr`, `follow_up`).
    pub spawned: std::collections::BTreeMap<String, i64>,
    /// Every model the project's archived sessions ran on, for the model filter.
    pub models: Vec<String>,
    /// The figures by archive day, every day from the first to the last.
    pub daily: Vec<DayFigures>,
}

/// One archive day (`YYYY-MM-DD`, UTC): items finished, and their average seconds through the queue and in GitHub Actions.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct DayFigures {
    pub day: String,
    pub finished: i64,
    pub queued: f64,
    pub checks: f64,
    /// `queued` and `checks` as the charts show them.
    pub queued_text: String,
    pub checks_text: String,
}

/// The archive day (`YYYY-MM-DD`) of an item, from `archived_at` as `NOW` writes it.
fn archive_day(a: &Archived) -> &str {
    a.item.archived_at.as_deref().map_or("", |t| t.get(..10).unwrap_or(t))
}

/// `kept`'s finished items by archive day, with the days between that have none as zeros.
fn daily_figures(conn: &Connection, kept: &[Archived]) -> Result<Vec<DayFigures>, String> {
    let mut days: std::collections::BTreeMap<String, DayFigures> = std::collections::BTreeMap::new();
    for a in kept.iter().filter(|a| a.item.kind.as_deref() != Some("conversation")) {
        let d = days.entry(archive_day(a).into()).or_default();
        d.finished += 1;
        d.queued += a.times.queued;
        d.checks += a.times.checks;
    }
    let (Some(first), Some(last)) = (days.keys().next().cloned(), days.keys().next_back().cloned()) else { return Ok(vec![]) };
    let mut stmt = conn.prepare("WITH RECURSIVE d(day) AS (SELECT ?1 UNION ALL SELECT date(day, '+1 day') FROM d WHERE day < ?2) SELECT day FROM d").map_err(err)?;
    let all: Vec<String> = stmt.query_map([&first, &last], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(all
        .into_iter()
        .map(|day| {
            let d = days.remove(&day).unwrap_or_default();
            let avg = |sum: f64| if d.finished > 0 { sum / d.finished as f64 } else { 0.0 };
            let (queued, checks) = (avg(d.queued), avg(d.checks));
            DayFigures { queued_text: span(queued), checks_text: span(checks), queued, checks, finished: d.finished, day }
        })
        .collect())
}

/// An archived item's times by figure: through the queue, working, total, agent, waiting for the user, questions
/// answered, GitHub Actions, resolving conflicts.
fn time_figures(a: &Archived) -> [(&'static str, f64); 8] {
    let t = &a.times;
    let v = [t.queued, t.working, t.total, a.usage.agent_secs, t.waiting, t.questions.iter().sum(), t.checks, t.conflict];
    std::array::from_fn(|n| (TIME_FIGURES[n], v[n]))
}

const TIME_FIGURES: [&str; 8] = ["queued", "working", "total", "agent", "waiting", "questions", "checks", "conflict"];

/// The archived items the filters keep and not discarded, with their times.
fn kept_items(conn: &Connection, project: &str, f: &MetricFilters) -> Result<Vec<Archived>, String> {
    let ids: std::collections::HashSet<i64> = metric_rows(conn, project, f, "SELECT id FROM kept", None, |r| r.get(0))?.into_iter().collect();
    Ok(archived_queue_items(conn, project, false, &ArchivePage::ALL)?.into_iter().filter(|a| ids.contains(&a.item.id)).collect())
}

/// The project's archived items in figures, narrowed by `f`. Times come from each item's events (`times`), which SQL
/// cannot add up; the rest is counted in SQL.
pub fn project_metrics(conn: &Connection, project: &str, f: &MetricFilters) -> Result<Metrics, String> {
    let mut m = Metrics::default();
    let kept = kept_items(conn, project, f)?;
    m.items = kept.len() as i64;
    for a in &kept {
        for (k, v) in time_figures(a) {
            *m.times.entry(k.into()).or_default() += v;
        }
    }
    for k in TIME_FIGURES {
        let t = m.times.get(k).copied().unwrap_or_default();
        let per = if m.items > 0 { t / m.items as f64 } else { 0.0 };
        m.time_texts.insert(k.into(), format!("{} · {} per item", span(t), span(per)));
    }
    m.daily = daily_figures(conn, &kept)?;
    (m.finished, m.discarded, m.conversations) = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(SUM(deleted = 0 AND kind IS NOT 'conversation'), 0), COALESCE(SUM(deleted = 1), 0),
            COALESCE(SUM(deleted = 0 AND kind IS 'conversation'), 0) FROM sel",
        None,
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?[0];
    m.touches = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(detail, ''), COUNT(*), COUNT(DISTINCT item_id) FROM queue_events JOIN kept ON kept.id = item_id
         WHERE kind = 'action' GROUP BY detail ORDER BY COUNT(*) DESC, detail",
        None,
        |r| Ok(TouchCount { kind: r.get(0)?, count: r.get(1)?, items: r.get(2)? }),
    )?;
    m.tokens = metric_rows(
        conn,
        project,
        f,
        "SELECT COALESCE(model, ''), SUM(input), SUM(output), SUM(cache_read), SUM(cache_write) FROM queue_usage JOIN kept ON kept.id = item_id
         WHERE :model IS NULL OR model = :model GROUP BY model ORDER BY SUM(output) DESC, model",
        None,
        |r| Ok(ModelTokens { model: r.get(0)?, input: r.get(1)?, output: r.get(2)?, cache_read: r.get(3)?, cache_write: r.get(4)? }),
    )?;
    m.tools = metric_rows(
        conn,
        project,
        f,
        "SELECT t.tool, t.program, SUM(t.calls), COUNT(DISTINCT t.item_id) FROM queue_tool_calls t JOIN kept ON kept.id = t.item_id
         LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
         WHERE :model IS NULL OR u.model = :model
         GROUP BY t.tool, t.program ORDER BY SUM(t.calls) DESC, t.tool, t.program",
        None,
        |r| Ok(ToolCount { tool: r.get(0)?, program: r.get(1)?, calls: r.get(2)?, items: r.get(3)? }),
    )?;
    m.spawned = metric_rows(
        conn,
        project,
        f,
        "SELECT spawn_type, COUNT(*) FROM queue_items JOIN kept USING (id) WHERE parent_id IS NOT NULL AND spawn_type IS NOT NULL GROUP BY spawn_type",
        None,
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?
    .into_iter()
    .collect();
    let mut stmt = conn
        .prepare("SELECT DISTINCT u.model FROM queue_usage u JOIN queue_items i ON i.id = u.item_id WHERE i.project_id = ?1 AND i.archived_at IS NOT NULL AND u.model IS NOT NULL ORDER BY u.model")
        .map_err(err)?;
    m.models = stmt.query_map([project], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(m)
}

/// The archived items behind one figure of `project_metrics`, newest first: `finished`, `discarded`, `conversations`,
/// `time:<figure>` (the items it is not zero for), `day:<YYYY-MM-DD>` (the items finished that day), `touch:<kind>`, `model:<model>`, `tool:<tool>:<program>` or
/// `spawned:<spawn type>`.
pub fn metric_items(conn: &Connection, project: &str, f: &MetricFilters, figure: &str) -> Result<Vec<Archived>, String> {
    let (kind, arg) = figure.split_once(':').unwrap_or((figure, ""));
    match kind {
        "time" => filter_kept_items(conn, project, f, |a| has_time(a, arg)),
        "day" => filter_kept_items(conn, project, f, |a| finished_on(a, arg)),
        _ => {
            let sql = pick_figure_query(kind).ok_or_else(|| format!("No such figure: {figure}"))?;
            load_selected_items(conn, project, f, sql, arg)
        }
    }
}

/// The items `kept_items` gives that `keep` is true for.
fn filter_kept_items(conn: &Connection, project: &str, f: &MetricFilters, keep: impl FnMut(&Archived) -> bool) -> Result<Vec<Archived>, String> {
    Ok(kept_items(conn, project, f)?.into_iter().filter(keep).collect())
}

/// Whether the item's time `figure` (one of `TIME_FIGURES`) is above zero.
fn has_time(a: &Archived, figure: &str) -> bool {
    time_figures(a).iter().any(|(k, v)| *k == figure && *v > 0.0)
}

/// Whether the item finished, as opposed to being a conversation, on archive day `day`.
fn finished_on(a: &Archived, day: &str) -> bool {
    a.item.kind.as_deref() != Some("conversation") && archive_day(a) == day
}

/// The query, run after `METRIC_SEL`, that selects the ids behind a figure of kind `kind`; None for an unknown kind.
fn pick_figure_query(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "finished" => "SELECT id FROM sel WHERE deleted = 0 AND kind IS NOT 'conversation'",
        "discarded" => "SELECT id FROM sel WHERE deleted = 1",
        "conversations" => "SELECT id FROM sel WHERE deleted = 0 AND kind IS 'conversation'",
        "touch" => "SELECT item_id FROM queue_events JOIN kept ON kept.id = item_id WHERE kind = 'action' AND COALESCE(detail, '') = :arg",
        "model" => "SELECT item_id FROM queue_usage JOIN kept ON kept.id = item_id WHERE COALESCE(model, '') = :arg",
        "tool" => {
            "SELECT t.item_id FROM queue_tool_calls t JOIN kept ON kept.id = t.item_id
             LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
             WHERE t.tool || ':' || t.program = :arg AND (:model IS NULL OR u.model = :model)"
        }
        "spawned" => "SELECT id FROM queue_items JOIN kept USING (id) WHERE spawn_type = :arg",
        _ => return None,
    })
}

/// The archived items, discarded ones too, whose ids `sql` selects; `arg` is bound as `:arg` when `sql` uses it.
fn load_selected_items(conn: &Connection, project: &str, f: &MetricFilters, sql: &str, arg: &str) -> Result<Vec<Archived>, String> {
    let ids: std::collections::HashSet<i64> = metric_rows(conn, project, f, sql, sql.contains(":arg").then_some(arg), |r| r.get(0))?.into_iter().collect();
    Ok(archived_queue_items(conn, project, true, &ArchivePage::ALL)?.into_iter().filter(|a| ids.contains(&a.item.id)).collect())
}

/// The live item or conversation running in tmux pane `pane`, if one does.
pub fn pane_item(conn: &Connection, pane: &str) -> Result<Option<i64>, String> {
    conn.query_row("SELECT id FROM queue_items WHERE worker_pane = ?1 AND archived_at IS NULL", [pane], |r| r.get(0)).optional().map_err(err)
}

/// Records what the user did to the live item in tmux pane `pane`, if one runs there.
pub fn pane_action(conn: &Connection, pane: &str, action: &str) -> Result<(), String> {
    pane_item(conn, pane)?.map_or(Ok(()), |id| add_event(conn, id, "action", Some(action)))
}

/// Marks item `id` as spawned by item `parent` (`kind`: proposed, cleanup, checks, conflict, change or merged): it
/// joins the parent's group, as a follow-up if the parent had opened its pull request, else as before it.
pub fn set_spawn(conn: &Connection, id: i64, parent: i64, kind: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET parent_id = p.id, group_id = p.group_id, spawn_kind = ?3,
            spawn_type = CASE WHEN p.pr_number IS NULL THEN 'before_pr' ELSE 'follow_up' END
         FROM (SELECT id, group_id, pr_number FROM queue_items WHERE id = ?2) AS p WHERE queue_items.id = ?1 AND ?1 <> ?2",
        params![id, parent, kind],
    )
    .map(|_| ())
    .map_err(err)
}

/// How many items each of the project's groups spawned, by spawn type: `(group_id, spawn_type, count)`.
pub fn spawn_counts(conn: &Connection, project: &str) -> Result<Vec<(i64, String, i64)>, String> {
    let mut stmt = conn
        .prepare("SELECT group_id, spawn_type, COUNT(*) FROM queue_items WHERE project_id = ?1 AND parent_id IS NOT NULL GROUP BY group_id, spawn_type")
        .map_err(err)?;
    let rows = stmt.query_map([project], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    rows
}

/// The first item that opened pull request `number` in `folder`, archived or not.
pub fn item_for_pr(conn: &Connection, folder: &str, number: i64) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MIN(id) FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2", params![folder, number], |r| r.get(0)).map_err(err)
}

/// The working trees items other than `id` recorded for pull request `number` in `folder` or its branch `branch`,
/// archived ones too, newest first.
pub fn pr_worktrees(conn: &Connection, folder: &str, number: i64, branch: &str, id: i64) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT worktree FROM queue_items WHERE pr_folder = ?1 AND (pr_number = ?2 OR branch = ?3) AND id <> ?4 AND worktree IS NOT NULL ORDER BY id DESC")
        .map_err(err)?;
    let trees = stmt.query_map(params![folder, number, branch, id], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    trees
}

/// The `deklonk` item spawned by item `id` (queue.rs `add_finishing`), archived or not: a pull request gets one ever.
pub fn deklonk_of(conn: &Connection, id: i64) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MIN(id) FROM queue_items WHERE kind = 'deklonk' AND parent_id = ?1", params![id], |r| r.get(0)).map_err(err)
}

/// Whether item `id` has recorded the checks run on head commit `head`.
pub fn has_checks_run(conn: &Connection, id: i64, head: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM queue_events WHERE item_id = ?1 AND kind = 'checks_run' AND json_extract(detail, '$.head') = ?2)",
        params![id, head],
        |r| r.get(0),
    )
    .map_err(err)
}

/// One row of `queue_events`, with its times in Unix seconds; `started` and `finished` for a `checks_run` only.
pub struct Event {
    pub kind: String,
    pub detail: Option<String>,
    pub at: f64,
    pub started: Option<f64>,
    pub finished: Option<f64>,
}

/// An item's times in seconds, and how often the user touched it, worked out from its events (`times`).
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Times {
    /// Created to archived (or now).
    pub total: f64,
    /// In the queue, waiting for a worker.
    pub queued: f64,
    /// A worker running, summed over its attempts.
    pub working: f64,
    /// Waiting for the user: proposed, on hold, failed, stopped or in review (its pull request waiting for a merge), and
    /// each question until it was answered.
    pub waiting: f64,
    /// The pull request in conflict with its base until the conflict cleared.
    pub conflict: f64,
    /// Each question to the user, until answered.
    pub questions: Vec<f64>,
    /// GitHub Actions: each run's first start to last finish, summed; how many runs, and how many failed.
    pub checks: f64,
    pub checks_runs: i64,
    pub checks_failed: i64,
    /// From a failed run's finish to the next run's start: the time spent fixing it.
    pub fixing: f64,
    /// The user's actions on the item, by kind (add, answer, message, restart, stop, merge, discard, ...).
    pub touches: std::collections::BTreeMap<String, i64>,
}

/// Adds `span` seconds spent in `state` to the figure it counts toward.
fn add_span(t: &mut Times, state: Option<&str>, span: f64) {
    match state {
        Some("queued") => t.queued += span,
        Some("working") => t.working += span,
        Some("proposed" | "hold" | "failed" | "work_failed" | "stopped" | "review") => t.waiting += span,
        _ => {}
    }
}

/// Works out an item's `Times` from its events in time order; spans still open end at `now`.
pub fn times(events: &[Event], now: f64) -> Times {
    let mut t = Times::default();
    let end = events.iter().find(|e| e.kind == "archived").map_or(now, |e| e.at);
    t.total = end - events.first().map_or(end, |e| e.at);
    let (mut state, mut since) = (None::<&str>, 0.0);
    let (mut asked, mut conflict, mut failed_at) = (None, None, None::<f64>);
    for e in events {
        match e.kind.as_str() {
            "created" | "report" | "note" | "renamed" => {}
            "asked" => asked = asked.or(Some(e.at)),
            "answered" => {
                if let Some(a) = asked.take() {
                    t.questions.push(e.at - a);
                }
            }
            "conflict" => conflict = conflict.or(Some(e.at)),
            "conflict_cleared" => t.conflict += conflict.take().map_or(0.0, |c| e.at - c),
            "checks_run" => {
                let (Some(a), Some(b)) = (e.started, e.finished) else { continue };
                t.checks += b - a;
                t.checks_runs += 1;
                t.fixing += failed_at.take().map_or(0.0, |f| (a - f).max(0.0));
                let passed = e.detail.as_deref().and_then(|d| serde_json::from_str::<serde_json::Value>(d).ok()).is_some_and(|d| d["passed"] == true);
                if !passed {
                    t.checks_failed += 1;
                    failed_at = Some(b);
                }
            }
            "action" => *t.touches.entry(e.detail.clone().unwrap_or_default()).or_default() += 1,
            // A state entered, or the item archived: the state it leaves gets its span.
            kind if e.at <= end => {
                add_span(&mut t, state, e.at - since);
                (state, since) = (if kind == "archived" { None } else { Some(kind) }, e.at);
            }
            _ => {}
        }
    }
    add_span(&mut t, state, end - since);
    // A question or conflict still open when the item ended counts up to its end.
    t.questions.extend(asked.map(|a| end - a));
    t.conflict += conflict.map_or(0.0, |c| end - c);
    t.waiting += t.questions.iter().sum::<f64>();
    t
}

/// Sets the state and clears the error; `queued` from `hold` only, so a Cancel never undoes a triager's run.
pub fn set_queue_state(conn: &Connection, id: i64, state: &str) -> Result<(), String> {
    let from = if state == "queued" { "hold" } else { "queued" };
    conn.execute(&format!("UPDATE queue_items SET state = ?2, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = ?3"), params![id, state, from])
        .map(|_| ())
        .map_err(err)
}

/// Moves a queued or held item to the bottom of `project`'s queue and back to triage under session
/// `triager_session_id` (None: the queue loop starts one, `untriaged`), as its brief was written for the old project;
/// refused once a worker has taken it. A held item is no longer held: once triaged it is queued.
pub fn move_queue_item_to_project(conn: &Connection, id: i64, project: &str, triager_session_id: Option<&str>) -> Result<(), String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET project_id = ?2, position = (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?2),
                    state = 'triaging', triager_session_id = ?3, hold_after_triage = 0, error = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('queued', 'hold')"
            ),
            params![id, project, triager_session_id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("This item can no longer be moved.".into());
    }
    Ok(())
}

/// Starts a triager run on the item: Triaging under `triager_session_id`, with the change asked for (None for a first brief,
/// or to keep the note of a run being retried).
pub fn start_triage(conn: &Connection, id: i64, triager_session_id: &str, note: Option<&str>) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'triaging', triager_session_id = ?2, note = COALESCE(?3, note), error = NULL, updated_at = {NOW} WHERE id = ?1"),
        params![id, triager_session_id, note],
    )
    .map(|_| ())
    .map_err(err)
}

/// Replaces a `clarify` item's text with `text`, which answers its questions, and sends it back to triage under
/// session `triager_session_id`. False when the item is no longer waiting in `clarify`.
pub fn answer_clarify(conn: &Connection, id: i64, text: &str, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET text = ?2, clarify = NULL, state = 'triaging', triager_session_id = ?3, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'clarify'"),
            params![id, text, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Replaces the text of an item no worker has taken (proposed, queued, hold or clarify) with `text`. A proposed item has
/// no brief yet and keeps its state; any other goes back to triage under session `triager_session_id`, as its brief came
/// from the old text, and a held one goes back on hold once its new brief is written (`finish_triage`). False when a
/// worker has taken the item since it was read.
pub fn edit_queue_text(conn: &Connection, id: i64, text: &str, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET text = ?2,
                    hold_after_triage = CASE WHEN state = 'hold' THEN 1 ELSE hold_after_triage END,
                    triager_session_id = CASE WHEN state = 'proposed' THEN triager_session_id ELSE ?3 END,
                    state = CASE WHEN state = 'proposed' THEN 'proposed' ELSE 'triaging' END,
                    clarify = NULL, error = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('proposed', 'queued', 'hold', 'clarify')"
            ),
            params![id, text, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// The brief a triager wrote, saved unless a later run (Retry or Request changes) has taken the item since.
/// A brief rewritten at the user's request goes to the bottom of the queue; one rewritten from a worker's report
/// keeps its place. Either way the worker's attempts start again from 0.
pub struct Brief<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub persona: &'a str,
    pub model: &'a str,
    pub model_reason: &'a str,
    pub size: &'a str,
    pub category: &'a str,
    /// Safe to merge without a person reading it once deklonked and green, and why (`QueueItem::automerge`).
    pub automerge: bool,
    pub automerge_reason: &'a str,
    /// Questions about an unclear item: when any, the item goes to `clarify` instead of `queued`.
    pub clarify: &'a [crate::sessions::Ask],
}

pub fn finish_triage(conn: &Connection, id: i64, triager_session_id: &str, b: &Brief) -> Result<bool, String> {
    let sql = format!(
        "UPDATE queue_items SET state = CASE WHEN ?10 IS NOT NULL THEN 'clarify' WHEN hold_after_triage THEN 'hold' ELSE 'queued' END,
            hold_after_triage = CASE WHEN ?10 IS NULL THEN 0 ELSE hold_after_triage END, clarify = ?10, name = NULLIF(?9, ''),
            description = ?3, persona = ?4, model = COALESCE(fixed_model, ?5),
            model_reason = CASE WHEN fixed_model IS NULL THEN ?6 ELSE 'Chosen when Harness added it.' END, size = ?7,
            category = CASE WHEN added_by IS NULL THEN NULLIF(?8, '') ELSE 'chore' END, error = NULL, updated_at = {NOW},
            position = CASE WHEN note IS NULL THEN position
                ELSE (SELECT MAX(position) + 1 FROM queue_items q WHERE q.project_id = queue_items.project_id) END,
            automerge = ?11, automerge_reason = NULLIF(?12, ''), note = NULL, worker_report = NULL, attempts = 0
         WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"
    );
    let clarify = (!b.clarify.is_empty()).then(|| serde_json::to_string(b.clarify).unwrap_or_default());
    let n = conn
        .execute(&sql, params![id, triager_session_id, b.description, b.persona, b.model, b.model_reason, b.size, b.category, b.name, clarify, b.automerge, b.automerge_reason])
        .map_err(err)?;
    Ok(n > 0)
}

/// Puts item `id` on hold if it is still Triaging under `triager_session_id`, so its triager can move it to another
/// project (queue.rs `record_triage_move`); false when another run has taken it, or it is gone.
pub fn hold_triaging(conn: &Connection, id: i64, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET state = 'hold', updated_at = {NOW} WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"),
            params![id, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

pub fn fail_triage(conn: &Connection, id: i64, triager_session_id: &str, error: &str) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'failed', error = ?3, updated_at = {NOW} WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"),
        params![id, triager_session_id, error],
    )
    .map(|_| ())
    .map_err(err)
}

/// The items whose triager failed, oldest first.
pub fn failed_triages(conn: &Connection) -> Result<Vec<i64>, String> {
    let mut stmt = conn.prepare("SELECT id FROM queue_items WHERE state = 'failed' AND archived_at IS NULL ORDER BY id").map_err(err)?;
    let ids = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    ids
}

/// At app start: a triager does not outlive the app, so a row still triaging has lost it.
pub fn fail_all_triage(conn: &Connection) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'failed', error = 'Harness quit before the ticket was written.', updated_at = {NOW} WHERE state = 'triaging' AND archived_at IS NULL"),
        [],
    )
    .map(|_| ())
    .map_err(err)
}

/// Every queue item of every project, in queue order; the scheduler (queue.rs) groups them by project.
pub fn all_queue_items(conn: &Connection) -> Result<Vec<QueueItem>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE archived_at IS NULL ORDER BY position")).map_err(err)?;
    let items = stmt.query_map([], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

/// Hands a queued item to the worker just started in `pane`, numbered with the lowest number no other live pane holds;
/// false when the item is no longer queued.
pub fn start_work(conn: &Connection, id: i64, pane: &str, session_id: &str, branch: &str, worktree: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET state = 'working', worker_pane = ?2, worker_session_id = ?3, branch = ?4, worktree = ?5,
                    agent_number = (WITH RECURSIVE n(v) AS (SELECT 1 UNION ALL SELECT v + 1 FROM n WHERE v <= (SELECT COUNT(*) FROM queue_items WHERE agent_number IS NOT NULL))
                        SELECT MIN(v) FROM n WHERE v NOT IN (SELECT agent_number FROM queue_items WHERE worker_pane IS NOT NULL
                            AND archived_at IS NULL AND agent_number IS NOT NULL AND id != ?1)),
                    agent_kind = CASE WHEN ?2 LIKE 'json:%' THEN 'json' ELSE 'terminal' END,
                    agent_folder = CASE WHEN ?2 LIKE 'json:%' THEN substr(?2, 6) END,
                    error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'queued'"
            ),
            params![id, pane, session_id, branch, worktree],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Records the pane a running worker or conversation moved to, and how it runs now (`json` or `terminal`); its JSON
/// agent's folder stays. False when it no longer runs.
pub fn set_agent_pane(conn: &Connection, id: i64, pane: &str, kind: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET worker_pane = ?2, agent_kind = ?3, updated_at = {NOW} WHERE id = ?1 AND worker_pane IS NOT NULL AND archived_at IS NULL"),
            params![id, pane, kind],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// How many worker starts that fail or die without a report an item gets before it goes to `work_failed`.
pub const WORK_ATTEMPTS: i64 = 2;

/// The user ended a working item's worker: `stopped`, in the same place. The worker's session id stays, so its page
/// still opens.
pub fn stop_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET state = 'stopped', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'working'"), [id])
        .map(|_| ())
        .map_err(err)
}

/// A worker failed: its start (`from` is `queued`) or it died without a report (`from` is `working`). The item
/// stays queued, to start again in the same place, until its last attempt, when it goes to `work_failed` with `error`.
pub fn fail_work(conn: &Connection, id: i64, from: &str, error: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET attempts = attempts + 1, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW},
                state = CASE WHEN attempts + 1 >= {WORK_ATTEMPTS} THEN 'work_failed' ELSE 'queued' END,
                error = CASE WHEN attempts + 1 >= {WORK_ATTEMPTS} THEN ?3 ELSE NULL END
             WHERE id = ?1 AND state = ?2"
        ),
        params![id, from, error],
    )
    .map(|_| ())
    .map_err(err)
}

/// Retry or Start again on an item whose worker failed or was ended: queued again, in the same place, with its
/// attempts from 0.
pub fn retry_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'queued', attempts = 0, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state IN ('work_failed', 'stopped')"),
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported that it stopped without finishing: the item goes to the triager under `triager_session_id`
/// with the report.
pub fn report_work(conn: &Connection, id: i64, triager_session_id: &str, report: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'triaging', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, triager_session_id = ?2, worker_report = ?3, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, triager_session_id, report],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported `brief wrong`: the item waits in `clarify`, with the report and no questions, for a conversation
/// with the user.
pub fn report_brief_wrong(conn: &Connection, id: i64, report: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'clarify', clarify = NULL, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, worker_report = ?2, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, report],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported `done` with pull request `number`, read in `folder`: the item waits on its checks with the worker
/// kept.
/// Keeps a worker's `done` report on the item, for the archive.
pub fn save_report(conn: &Connection, id: i64, report: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET worker_report = ?2 WHERE id = ?1", params![id, report]).map(|_| ()).map_err(err)
}

/// The user ended the worker kept on item `id` while its checks run: the worker is gone, and the item waits on the checks.
pub fn close_checks_worker(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'checks'"), [id]).map(|_| ()).map_err(err)
}

/// The checks of item `id`'s open pull request passed: its worker is closed, and the item waits for the merge in `review`.
pub fn review_checks(conn: &Connection, id: i64) -> Result<(), String> {
    leave_checks(conn, id, "review")
}

/// Item `id`'s pull request was closed without a merge: its worker is closed, and the item is `stopped` until the user
/// starts it again.
pub fn stop_checks(conn: &Connection, id: i64) -> Result<(), String> {
    leave_checks(conn, id, "stopped")
}

/// Item `id`, waiting on its checks or in review, goes to `state` with its worker closed.
fn leave_checks(conn: &Connection, id: i64, state: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = ?2, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW}
             WHERE id = ?1 AND state IN ('checks', 'review')"
        ),
        params![id, state],
    )
    .map(|_| ())
    .map_err(err)
}

/// The user moved item `id` out of `checks`: to `work_failed`, with an error saying so, or back to `queued` for a new
/// worker, its attempts counted from none. Its worker is closed. False when it was no longer waiting on its checks.
pub fn leave_checks_by_hand(conn: &Connection, id: i64, state: &str) -> Result<bool, String> {
    let error = match state {
        "work_failed" => Some("Marked failed while its checks ran."),
        "queued" => None,
        _ => return Err(format!("An item waiting on its checks cannot be set to {state}.")),
    };
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET state = ?2, error = ?3, attempts = 0, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL,
                    updated_at = {NOW} WHERE id = ?1 AND state = 'checks'"
            ),
            params![id, state, error],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// A worker reported its brief done without a pull request: its pane is closed, and the item waits in review for the
/// user to look at it.
pub fn review_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'review', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'working'"),
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// The checks of item `id`'s pull request, in review, run again (a new push, or a run started again): it waits on them.
pub fn rerun_checks(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET state = 'checks', updated_at = {NOW} WHERE id = ?1 AND state = 'review'"), [id]).map(|_| ()).map_err(err)
}

/// Item `id`'s branch is now `branch`: the head of the pull request its worker opened.
pub fn set_branch(conn: &Connection, id: i64, branch: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET branch = ?2 WHERE id = ?1", params![id, branch]).map(|_| ()).map_err(err)
}

/// Item `id`'s pull request is in the repository at `folder`.
pub fn set_pr_folder(conn: &Connection, id: i64, folder: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET pr_folder = ?2 WHERE id = ?1", params![id, folder]).map(|_| ()).map_err(err)
}

pub fn await_checks(conn: &Connection, id: i64, number: i64, folder: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'checks', pr_number = ?2, pr_folder = ?3, pr_failure = NULL, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, number, folder],
    )
    .map(|_| ())
    .map_err(err)
}

/// The sessions of the queue workers Harness started on `branch`, archived items' included: each item's current one and
/// those that ended (`save_usage`).
pub fn branch_sessions(conn: &Connection, branch: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT worker_session_id FROM queue_items WHERE branch = ?1 AND worker_session_id IS NOT NULL
             UNION SELECT u.session FROM queue_usage u JOIN queue_items i ON i.id = u.item_id WHERE i.branch = ?1 AND u.role = 'worker'",
        )
        .map_err(err)?;
    let sessions = stmt.query_map([branch], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    sessions
}

/// Sets the working tree item `id` holds: a slot it took, or None once it gave the slot back.
pub fn set_worktree(conn: &Connection, id: i64, worktree: Option<&str>) -> Result<(), String> {
    // A working tree taken ends the wait for one.
    let sql = "UPDATE queue_items SET worktree = ?2, waiting = CASE WHEN ?2 IS NULL THEN waiting END, waiting_since = CASE WHEN ?2 IS NULL THEN waiting_since END WHERE id = ?1";
    conn.execute(sql, params![id, worktree]).map(|_| ()).map_err(err)
}

/// The name of task `id`'s agent: the one it has, else a new one no agent had before (names.rs `next_name`, from pair
/// `start`), recorded for the task.
pub fn name_agent(conn: &Connection, id: i64, start: usize) -> Result<String, String> {
    let had: Option<String> = conn.query_row("SELECT agent_name FROM queue_items WHERE id = ?1", [id], |r| r.get(0)).map_err(err)?;
    if let Some(name) = had {
        return Ok(name);
    }
    let mut stmt = conn.prepare("SELECT name FROM agent_names").map_err(err)?;
    let used = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
    let name = crate::names::next_name(&used, start);
    conn.execute("INSERT INTO agent_names (name, task_id) VALUES (?1, ?2)", params![name, id]).map_err(err)?;
    conn.execute("UPDATE queue_items SET agent_name = ?2 WHERE id = ?1", params![id, name]).map_err(err)?;
    Ok(name)
}

/// Agent `name` now runs as Claude Code session `session_id`.
pub fn set_agent_session(conn: &Connection, name: &str, session_id: &str) -> Result<(), String> {
    conn.execute("UPDATE agent_names SET session_id = ?2 WHERE name = ?1", params![name, session_id]).map(|_| ()).map_err(err)
}

/// Item `id`'s idle worker lost its working tree `tree` to a waiting item: it holds none until `worktree_cli` gives it
/// one again.
pub fn take_tree(conn: &Connection, id: i64, tree: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET worktree = NULL, taken_tree = ?2 WHERE id = ?1", params![id, tree]).map(|_| ()).map_err(err)
}

/// Item `id`'s worker has a working tree again, so no tree of its was taken since.
pub fn forget_taken_tree(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET taken_tree = NULL WHERE id = ?1", [id]).map(|_| ()).map_err(err)
}

/// Records why item `id` waits for a working tree, keeping when it started waiting; None ends the wait.
pub fn set_waiting(conn: &Connection, id: i64, reason: Option<&str>) -> Result<(), String> {
    let sql = "UPDATE queue_items SET waiting = ?2, waiting_since = CASE WHEN ?2 IS NULL THEN NULL ELSE COALESCE(waiting_since, CAST(strftime('%s', 'now') AS INTEGER)) END WHERE id = ?1";
    conn.execute(sql, params![id, reason]).map(|_| ()).map_err(err)
}

/// Item `id` stopped waiting for now but keeps its place in the line (`waiting_since`), so the panda goes until it waits again.
pub fn pause_waiting(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET waiting = NULL WHERE id = ?1", params![id]).map(|_| ()).map_err(err)
}

/// Records the pull request's link and the head whose failed checks went to the worker.
pub fn saw_checks(conn: &Connection, id: i64, url: &str, head: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET pr_url = ?2, checks_head = ?3 WHERE id = ?1", params![id, url, head]).map(|_| ()).map_err(err)
}

/// The checks failed and no worker is kept on the item (its pane is gone, or the item was in review): queued again in
/// the same place, for a new worker to fix `failure`.
pub fn requeue_checks(conn: &Connection, id: i64, head: &str, failure: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'queued', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, checks_head = ?2, pr_failure = ?3, attempts = 0,
                updated_at = {NOW} WHERE id = ?1 AND state IN ('checks', 'review')"
        ),
        params![id, head, failure],
    )
    .map(|_| ())
    .map_err(err)
}

/// A pull request a `conflict` item resolves the conflicts of (`note`: its base branch), or one an old `merged` item
/// cleaned up after; Harness no longer adds `merged` items, but old saved ones load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergedPr {
    pub number: i64,
    pub title: String,
    pub branch: String,
    pub note: String,
    /// The branch it merged into when that is another pull request's, not the default branch: the main checkout is not updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into_branch: Option<String>,
    /// For a `conflict` item's pull request, the working tree its conflicts are resolved in, once its worker starts: the
    /// one the pull request's branch is checked out in (queue.rs `own_trees`); None when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// For a `conflict` item's pull request, whether the item that opened it waits for the user to merge
    /// (`pr_waits_for_user`): its worker leaves it open once its checks pass.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_user: bool,
}

/// An item Harness adds for a pull request: failed checks, conflicts or a change asked for (queue.rs `add_finishing`).
pub struct NewFinishing<'a> {
    pub project: &'a str,
    pub position: i64,
    pub kind: &'a str,
    pub text: &'a str,
    /// What the item card lists under its title.
    pub description: &'a str,
    pub model: &'a str,
    pub branch: Option<&'a str>,
    pub worktree: Option<&'a str>,
    pub number: i64,
    pub folder: &'a str,
    /// Set for an item that goes through triage first, as its triager's session; None queues it as written.
    pub triager: Option<&'a str>,
    /// For a `conflict` item, its pull request.
    pub merged: Option<&'a MergedPr>,
}

/// Inserts the item at `position`, moving the items there and below down one; returns its id.
pub fn add_finishing_item(conn: &Connection, n: &NewFinishing) -> Result<i64, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    // Found before the insert, which would match itself; a pull request no item opened starts its own group.
    let parent = item_for_pr(&tx, n.folder, n.number)?;
    tx.execute("UPDATE queue_items SET position = position + 1 WHERE project_id = ?1 AND position >= ?2", params![n.project, n.position]).map_err(err)?;
    let id = tx
        .query_row(
            &format!(
                "INSERT INTO queue_items (project_id, position, state, text, images, description, persona, model, size, overlaps,
                    branch, worktree, kind, pr_number, pr_folder, triager_session_id, merged_prs, agent_written, created_at, updated_at)
                 VALUES (?1, ?2, CASE WHEN ?10 IS NULL THEN 'queued' ELSE 'triaging' END, ?3, '[]', ?12, 'coder', ?4, 'small', '[]',
                    ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, {NOW}, {NOW}) RETURNING id"
            ),
            params![
                n.project,
                n.position,
                n.text,
                n.model,
                n.branch,
                n.worktree,
                n.kind,
                n.number,
                n.folder,
                n.triager,
                n.merged.map(|m| serde_json::to_string(&[m]).unwrap_or_default()),
                n.description
            ],
            |r| r.get(0),
        )
        .map_err(err)?;
    if let Some(parent) = parent {
        set_spawn(&tx, id, parent, n.kind)?;
    }
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Sets the text, description and pull requests of a `conflict` item that has not started; false when it has (or is gone),
/// so a worker that started in between keeps the item it was given.
pub fn update_merged_item(conn: &Connection, id: i64, text: &str, description: &str, prs: &[MergedPr]) -> Result<bool, String> {
    let prs = serde_json::to_string(prs).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET text = ?2, description = ?3, merged_prs = ?4, updated_at = {NOW} WHERE id = ?1 AND state = 'queued' AND worker_pane IS NULL"),
            params![id, text, description, prs],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Conflict item `id`, whose worker is running, resolves pull requests `prs` too, under the new text `text` and
/// description `description`. A worker that reported done goes back to `working`, so the item waits for its next
/// report. False when the worker was closed in between.
pub fn update_started_merged_item(conn: &Connection, id: i64, text: &str, description: &str, prs: &[MergedPr]) -> Result<bool, String> {
    let prs = serde_json::to_string(prs).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET text = ?2, description = ?3, merged_prs = ?4,
                    state = CASE WHEN state IN ('checks', 'review') THEN 'working' ELSE state END, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('working', 'checks', 'review', 'talking') AND worker_pane IS NOT NULL"
            ),
            params![id, text, description, prs],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Moves an item before `before` (an item of the same project), or to the bottom when None.
pub fn move_queue_item(conn: &Connection, id: i64, before: Option<i64>) -> Result<(), String> {
    let item = queue_item(conn, id)?;
    let mut ids: Vec<i64> = queue_items(conn, &item.project_id)?.into_iter().map(|i| i.id).filter(|&i| i != id).collect();
    let at = before.and_then(|b| ids.iter().position(|&i| i == b)).unwrap_or(ids.len());
    ids.insert(at, id);
    let tx = conn.unchecked_transaction().map_err(err)?;
    for (n, i) in ids.iter().enumerate() {
        tx.execute("UPDATE queue_items SET position = ?2 WHERE id = ?1", params![i, n as i64 + 1]).map_err(err)?;
    }
    tx.execute(&format!("UPDATE queue_items SET updated_at = {NOW} WHERE id = ?1"), params![id]).map_err(err)?;
    tx.commit().map_err(err)
}

/// Sets the item's `model`, `persona` or `size`; its place stays.
pub fn set_queue_choice(conn: &Connection, id: i64, field: &str, value: &str) -> Result<(), String> {
    let column = match field {
        "model" => "model",
        "persona" => "persona",
        "size" => "size",
        _ => return Err(format!("An item has no {field} to change.")),
    };
    conn.execute(&format!("UPDATE queue_items SET {column} = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, value])
        .map(|_| ())
        .map_err(err)
}

pub fn set_queue_paused(conn: &Connection, id: i64, on: bool) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET paused = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, on]).map(|_| ()).map_err(err)
}

pub fn set_queue_overnight(conn: &Connection, id: i64, on: bool) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET overnight = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, on]).map(|_| ()).map_err(err)
}

/// Every image a queue item holds, which attachments::clean must keep.
pub fn queue_images(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT images FROM queue_items").map_err(err)?;
    let rows: Vec<String> = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(rows.iter().flat_map(|j| serde_json::from_str::<Vec<String>>(j).unwrap_or_default()).collect())
}

fn update(
    conn: &Connection,
    id: &str,
    set: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Project, String> {
    let sql =
        format!("UPDATE projects SET {set}, updated_at = {NOW} WHERE id = ?1 RETURNING {COLUMNS}");
    let project = conn
        .query_row(&sql, params, to_project)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No project with id {id}."))?;
    with_sessions(conn, project)
}

/// Fills in what `to_project` leaves empty: the project's linked rows, its settings, and how many items its queue holds.
fn with_sessions(conn: &Connection, mut project: Project) -> Result<Project, String> {
    let id = project.id.clone();
    project.session_ids = read_project_rows(conn, "SELECT session_id FROM project_sessions WHERE project_id = ?1 ORDER BY rowid", &id, |r| r.get(0))?;
    project.project_contexts = read_project_rows(conn, "SELECT path, tmux_session FROM project_contexts WHERE project_id = ?1 ORDER BY rowid", &id, to_folder)?;
    project.files = read_project_rows(conn, "SELECT path FROM project_files WHERE project_id = ?1 ORDER BY rowid", &id, |r| r.get(0))?;
    project.cloud_sessions = read_project_rows(conn, "SELECT path, tmux_session FROM project_cloud_sessions WHERE project_id = ?1 ORDER BY rowid", &id, to_folder)?;
    read_project_settings(conn, &mut project)?;
    project.queue = count_queue(conn, &id)?;
    Ok(project)
}

/// The rows `sql` selects for project `id` (bound as `?1`), each read by `map`.
fn read_project_rows<T>(conn: &Connection, sql: &str, id: &str, map: impl FnMut(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>, String> {
    let rows = conn.prepare(sql).map_err(err)?.query_map([id], map).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(rows)
}

fn to_folder(r: &Row) -> rusqlite::Result<Folder> {
    Ok(Folder { path: r.get(0)?, tmux_session: r.get(1)? })
}

/// The project's account, Automatic, production and Dependabot settings.
fn read_project_settings(conn: &Connection, project: &mut Project) -> Result<(), String> {
    let id = &project.id;
    project.account = get_setting(conn, &account_key(id))?.filter(|a| !a.is_empty());
    project.account_kind = project.account.as_deref().map_or(Ok(crate::accounts::Kind::Claude), |a| crate::accounts::kind(conn, a))?;
    project.automatic = is_automatic(conn, id)?;
    project.production = get_setting(conn, &production_key(id))?.as_deref() == Some("1");
    project.dependabot_prs = get_setting(conn, &dependabot_prs_key(id))?.as_deref() != Some("0");
    project.dependabot_overrides = get_setting(conn, &dependabot_overrides_key(id))?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    Ok(())
}

/// The project's own Automatic switch when it has one, else the app-wide one.
fn is_automatic(conn: &Connection, id: &str) -> Result<bool, String> {
    Ok(match get_setting(conn, &automatic_key(id))?.as_deref() {
        Some(own) => own == "1",
        None => get_setting(conn, AUTOMATIC)?.as_deref() != Some("false"),
    })
}

/// How many items the project's queue holds, without its conversations.
fn count_queue(conn: &Connection, id: &str) -> Result<usize, String> {
    let sql = "SELECT COUNT(*) FROM queue_items WHERE project_id = ?1 AND state <> 'talking' AND archived_at IS NULL";
    conn.query_row(sql, [id], |r| r.get::<_, i64>(0)).map(|n| n as usize).map_err(err)
}

fn to_project(row: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        archived: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        session_ids: Vec::new(),
        project_contexts: Vec::new(),
        files: Vec::new(),
        cloud_sessions: Vec::new(),
        account: None,
        account_kind: crate::accounts::Kind::Claude,
        automatic: false,
        production: false,
        dependabot_prs: true,
        dependabot_overrides: HashMap::new(),
        usage: None,
        queue: 0,
        paused: false,
        below_line: false,
    })
}

pub(crate) fn err(e: rusqlite::Error) -> String {
    format!("Database error: {e}")
}

pub mod shared;

#[cfg(test)]
mod tests;
