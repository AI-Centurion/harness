//! The schema steps.

/// Schema steps in order. Step N (1-based) brings `PRAGMA user_version` to N.
/// Append new steps; never edit a shipped one.
pub(super) const MIGRATIONS: &[&str] = &[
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
    // The user edited the item's brief by hand (`edit_queue_brief`): its triager keeps their text and fills in only the
    // fields it still needs. Cleared once a triager's brief is saved (`finish_triage`).
    "ALTER TABLE queue_items ADD COLUMN brief_edited INTEGER NOT NULL DEFAULT 0;",
    // The servers agents leave running for the user (db/servers.rs, servers.rs), each from its own copy of a working
    // tree, so a server never holds a working tree of the pools.
    "CREATE TABLE servers (id INTEGER PRIMARY KEY AUTOINCREMENT, project_id TEXT NOT NULL, name TEXT NOT NULL,
        url TEXT NOT NULL, pid INTEGER NOT NULL, folder TEXT NOT NULL, started_at TEXT NOT NULL, UNIQUE (project_id, name));",
    // Queue workers and conversations share one pool of working trees, sized by `working_trees_total` alone: the
    // workers' share of it goes.
    "DELETE FROM settings WHERE key = 'worker_trees';",
    // Each Claude account's newest usage reading (db/account_usage.rs), which was a file per account in the usage
    // folder, and the time its last refusal holds it at its limit until, which was another. `read_at` is unix
    // milliseconds, 0 for a row with a refusal and no reading yet. usage.rs `import_files` moves the files in.
    "CREATE TABLE account_usage (account TEXT PRIMARY KEY, five_pct REAL, five_resets INTEGER, week_pct REAL,
        week_resets INTEGER, read_at INTEGER NOT NULL, hit_until INTEGER);",
    // The body size in bytes of each Messages request the proxy relays (db/prompt_sizes.rs), as it came in and as
    // it was sent on after trimming. The proxy cannot tell which project a request is for, so there is none.
    "CREATE TABLE prompt_sizes (at TEXT NOT NULL, bytes_in INTEGER NOT NULL, bytes_out INTEGER NOT NULL);",
    // Whether the item's project was in Production when the item was added (db/queue_add.rs `PRODUCTION_NOW`): its pull
    // request shows the Code quality menu only when it was not. Items added before stay NULL, made outside Production.
    // And each press of a step of a pull request's Code quality menu (db/quality.rs), in the folder `gh` reads it in.
    "ALTER TABLE queue_items ADD COLUMN production INTEGER;
    CREATE TABLE code_quality_presses (folder TEXT NOT NULL, number INTEGER NOT NULL, step TEXT NOT NULL, pressed_at TEXT NOT NULL);",
    // The pull requests merged into each GitHub repository of a project (db/merged_prs.rs), which merged_sync.rs
    // copies from GitHub so the global metrics need not ask it: `repo` is `owner/name` in lower case, `merged_at` UTC,
    // `lines` added plus deleted. `merged_pr_syncs` holds, per repository, the last UTC day a sync read up to, and the
    // error of the last sync, which is NULL once one succeeds.
    "CREATE TABLE merged_prs (url TEXT PRIMARY KEY, repo TEXT NOT NULL, merged_at TEXT NOT NULL, lines INTEGER NOT NULL);
    CREATE INDEX merged_prs_repo ON merged_prs (repo);
    CREATE TABLE merged_pr_syncs (repo TEXT PRIMARY KEY, synced_day TEXT, error TEXT);",
    // Whether a server is for the user to look at (`harness server --user-facing`), listed on the project's row, or
    // the agent's own for its tests and builds, hidden and stopped when the agent ends; and the queue item whose agent
    // started it. Servers started before were all for the user, with no item recorded.
    "ALTER TABLE servers ADD COLUMN user_facing INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE servers ADD COLUMN item_id INTEGER;",
    // The branch of the working tree each server was started from (servers.rs `branch_of`), which titles it in the
    // project's server list. NULL for servers started before, or from a folder in no git working tree.
    "ALTER TABLE servers ADD COLUMN branch TEXT;",
    // Slack threads that mention the user (src-tauri/src/slack/poll.rs), each shown in its own tab beside the chats and
    // never to guests: the conversation and the thread's first message, keyed so a thread has one tab; where replies
    // go (`thread` or `channel`); its projects, which the Slack Triager picks; and its messages, by Slack ts. `triaged`
    // is 0 while the triager runs; `unread` counts messages since the tab was last read; an ended thread opens again
    // when a later message mentions the user.
    "CREATE TABLE slack_threads (id INTEGER PRIMARY KEY AUTOINCREMENT, channel TEXT NOT NULL, channel_name TEXT NOT NULL,
        thread_ts TEXT NOT NULL, reply_to TEXT NOT NULL, in_thread INTEGER NOT NULL, direct INTEGER NOT NULL, permalink TEXT NOT NULL,
        created_at TEXT NOT NULL, ended_at TEXT, triaged INTEGER NOT NULL DEFAULT 0, triage_error TEXT,
        unread INTEGER NOT NULL DEFAULT 0, UNIQUE (channel, thread_ts));
    CREATE TABLE slack_thread_projects (thread_id INTEGER NOT NULL, project TEXT NOT NULL, PRIMARY KEY (thread_id, project));
    CREATE TABLE slack_messages (thread_id INTEGER NOT NULL, ts TEXT NOT NULL, user TEXT NOT NULL, name TEXT NOT NULL,
        text TEXT NOT NULL, mention INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (thread_id, ts));",
    // A Slack thread's Claude (src-tauri/src/slack/agent.rs): the conversation the user brought in, and the ts of the
    // newest message it has been given, under which the tab draws the unseen line. Both NULL until Claude is brought in.
    "ALTER TABLE slack_threads ADD COLUMN agent_item INTEGER;
    ALTER TABLE slack_threads ADD COLUMN seen_ts TEXT;",
    // Whether the Slack triager found the projects from the message that mentions the user alone, so Bring in Claude
    // gives Claude only that message (src-tauri/src/slack/triage.rs). 0 for threads triaged before.
    "ALTER TABLE slack_threads ADD COLUMN mention_only INTEGER NOT NULL DEFAULT 0;",
    // The images attached to each Slack message (db/slack_messages.rs `SlackFile`), as a JSON array. Messages saved
    // before keep none.
    "ALTER TABLE slack_messages ADD COLUMN files TEXT NOT NULL DEFAULT '[]';",
    // A project kept out of every list the user picks a project from (db/projects.rs `visible_projects`): the one
    // Slack project every Slack thread's Claude starts in (now `system_project`). 0 for every project made before.
    "ALTER TABLE projects ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;",
    // The proxy now records only a conversation's first Messages request (one message). The rows before held every
    // turn and do not say how many messages each had, so their first messages cannot be picked out: drop them all.
    "DELETE FROM prompt_sizes;",
    // A direct or group message's tab shows its whole conversation, so its replies go there (db/slack.rs
    // `fixed_reply_to`); the triager had sent some into a thread under the tab's first message, where nobody saw them.
    // An open tab of a direct message that already has an older open one keeps its thread, as it does not follow the
    // conversation (src-tauri/src/slack/poll.rs `follows_conversation`).
    "UPDATE slack_threads SET reply_to = 'channel' WHERE direct = 1 AND NOT (ended_at IS NULL AND EXISTS
        (SELECT 1 FROM slack_threads o WHERE o.channel = slack_threads.channel AND o.direct = 1 AND o.ended_at IS NULL AND o.id < slack_threads.id));",
    // The ticket a queue item is nested under (db/bundles.rs): one worker does the lead and its nested tickets together,
    // on the lead's branch and in its pull request. Unlike `group_id` and `parent_id` (spawned by), it is set by the
    // triager or the user, and cleared when the item is edited, is left out of its lead's pull request, or its lead fails
    // or leaves the queue. NULL for every item before.
    "ALTER TABLE queue_items ADD COLUMN lead_id INTEGER;",
    // The hidden Slack project becomes System (db/hidden_projects.rs `system_project`), where every helper agent runs,
    // so the Slack conversations it holds carry over. A conversation's `role` says which helper it is (`slack`,
    // `feature-request`), NULL for the user's own; Slack conversations started before get `slack`. Each one-shot run
    // of the triager, judge, context mapper and Slack triager is a row of `system_runs` (db/system_runs.rs): its
    // role, a title, the Claude Code session whose transcript it left, and its end and error once it ends.
    "UPDATE projects SET name = 'System' WHERE hidden = 1 AND name = 'Slack';
    ALTER TABLE queue_items ADD COLUMN role TEXT;
    UPDATE queue_items SET role = 'slack' WHERE id IN (SELECT agent_item FROM slack_threads WHERE agent_item IS NOT NULL);
    CREATE TABLE system_runs (id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT NOT NULL, title TEXT NOT NULL,
        session_id TEXT NOT NULL, started_at TEXT NOT NULL, ended_at TEXT, error TEXT);",
    // The GitHub issue a queue item was made from with the issue pane's Triage button (db/issue_links.rs): Harness
    // writes the ticket's text into the issue after each triage and closes it when the item is archived. NULL for
    // every other item.
    "ALTER TABLE queue_items ADD COLUMN issue_url TEXT;",
    // Project timers (db/timers.rs): a cron string and a prompt a conversation is started with each time it fires,
    // paused or not, and when it last fired. Each fire is a run, with the conversation it started; the agent records
    // each issue it finds as a finding of its run (`harness timer finding`).
    "CREATE TABLE timers (id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT NOT NULL, cron TEXT NOT NULL,
        prompt TEXT NOT NULL, paused INTEGER NOT NULL DEFAULT 0, created TEXT NOT NULL, last_fired TEXT);
    CREATE TABLE timer_runs (id INTEGER PRIMARY KEY AUTOINCREMENT, timer INTEGER NOT NULL, queue_item INTEGER,
        started TEXT NOT NULL);
    CREATE TABLE timer_findings (id INTEGER PRIMARY KEY AUTOINCREMENT, run INTEGER NOT NULL, text TEXT NOT NULL,
        created TEXT NOT NULL);",
    // Phones and invited people reach Harness through the relay instead of Tailscale (src-tauri/src/remote.rs). Each
    // device and guest is known by the public key its browser makes, so the Tailscale devices, answers and invites
    // go: they would have to pair or be invited again anyway. A pairing code from the Pair phone dialog and an invite
    // link are each kept as a hash, used once. Push subscriptions were made from the Tailscale address, which the
    // phone no longer opens; phones subscribe again after pairing. The sharing switch keeps its value.
    "DROP TABLE paired_devices;
    DROP TABLE device_access;
    DELETE FROM invites;
    DELETE FROM push_subscriptions;
    CREATE TABLE devices (key TEXT PRIMARY KEY, name TEXT NOT NULL, access TEXT NOT NULL, added_at TEXT NOT NULL);
    CREATE TABLE pairing_codes (code TEXT PRIMARY KEY, access TEXT NOT NULL, created_at TEXT NOT NULL);
    CREATE TABLE invite_links (code TEXT PRIMARY KEY, chat_id INTEGER NOT NULL, created_at TEXT NOT NULL);
    UPDATE settings SET key = 'sharing' WHERE key = 'tailnet_sharing';
    DELETE FROM settings WHERE key = 'remote_token';",
    // A timer run keeps its agent's last answer once its conversation ends (src-tauri timers.rs `end_finished_run`),
    // and a finding the queue item made from it with its Create ticket button. NULL for every run and finding before.
    "ALTER TABLE timer_runs ADD COLUMN answer TEXT;
    ALTER TABLE timer_findings ADD COLUMN ticket INTEGER;",
    // The feature requester also takes bug reports, so its persona `feature-requester` is now `issue-reporter` and
    // the conversations it holds have role `issue-report`, not `feature-request` (db/hidden_projects.rs). The user's
    // personas (`persona_store`) and the plugins each persona may load (`plugin_access`) name it as a JSON string.
    "UPDATE queue_items SET persona = 'issue-reporter' WHERE persona = 'feature-requester';
    UPDATE queue_items SET role = 'issue-report' WHERE role = 'feature-request';
    UPDATE settings SET value = replace(value, '\"feature-requester\"', '\"issue-reporter\"')
        WHERE key IN ('persona_store', 'plugin_access');",
    // A conversation asked to move to another project (`harness conversation move`, db/pending_moves.rs): the app's
    // queue loop starts a conversation there that picks up from it, ends it, and deletes the row.
    "CREATE TABLE pending_moves (item_id INTEGER PRIMARY KEY, project_id TEXT NOT NULL, created_at TEXT NOT NULL);",
    // Slack messages the user reacted to with the emoji that pulls a thread into Harness (db/slack_reactions.rs),
    // once the poller has put each in its tab, so a reaction Slack lists again opens nothing.
    "CREATE TABLE slack_reactions_handled (channel TEXT NOT NULL, ts TEXT NOT NULL, handled_at TEXT NOT NULL,
        PRIMARY KEY (channel, ts));",
    // A timer run that needs attention shows a red unread mark in the sidebar until the user opens it
    // (db/timer_runs.rs `set_run_seen`). Every run before counts as seen, so old runs do not all light up.
    "ALTER TABLE timer_runs ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;
    UPDATE timer_runs SET seen = 1;",
    // Cloud sessions (`claude --cloud` and `--teleport` run from a project) are gone from the app.
    "DROP TABLE project_cloud_sessions;",
    // What each command an agent ran cost this Mac, and the disk space the build folders take each night
    // (db/command_runs.rs). `waited_seconds` is how long a step of `harness-command check` waited for its turn; the
    // three usage columns are NULL for a command that no look caught running, and `written_bytes` is a minimum.
    "CREATE TABLE command_runs (id INTEGER PRIMARY KEY, command TEXT NOT NULL, folder TEXT NOT NULL, repository TEXT,
        commit_hash TEXT, session_id TEXT, is_check_step INTEGER NOT NULL, started_at TEXT NOT NULL, seconds REAL NOT NULL,
        waited_seconds REAL, passed INTEGER, processor_seconds REAL, peak_memory_bytes INTEGER, written_bytes INTEGER);
    CREATE TABLE folder_sizes (id INTEGER PRIMARY KEY, folder TEXT NOT NULL, repository TEXT, bytes INTEGER NOT NULL,
        measured_at TEXT NOT NULL);",
    // The kinds of command Harness proposed to run on GitHub (commands_for_github.rs), so each is proposed once.
    "CREATE TABLE github_command_proposals (repository TEXT NOT NULL, command_kind TEXT NOT NULL, proposed_at TEXT NOT NULL,
        PRIMARY KEY (repository, command_kind));",
    // The commands agents started on GitHub (db/github_runs.rs). `request_id` is the first run's id of the call that
    // started them; `conclusion` is NULL until the run ended, `reported_at` until its agent was left the results.
    "CREATE TABLE github_runs (run_id INTEGER PRIMARY KEY, request_id INTEGER NOT NULL, item_id INTEGER NOT NULL,
        repository TEXT NOT NULL, branch TEXT NOT NULL, commit_hash TEXT NOT NULL, command TEXT NOT NULL, url TEXT NOT NULL,
        started_at TEXT NOT NULL, conclusion TEXT, finished_at TEXT, errors TEXT, reported_at TEXT);",
    // What a run on GitHub left for its agent, such as a coverage table (run_on_github/result.rs).
    "ALTER TABLE github_runs ADD COLUMN message TEXT;",
    // The sizes recorded so far are mostly of web searches and page reads, not of agents' first prompts
    // (proxy/first_prompt.rs), and do not say which.
    "DELETE FROM prompt_sizes;",
    // The Jira projects listed in each Harness project's sidebar (db/jira_projects.rs); `code` is Jira's project key.
    "CREATE TABLE jira_projects (project_id TEXT NOT NULL, site TEXT NOT NULL, code TEXT NOT NULL, name TEXT NOT NULL,
        added_at TEXT NOT NULL, PRIMARY KEY (project_id, site, code));",
    // Each GitHub and Jira issue as last fetched, by its address (db/issue_views.rs), so its pane opens at once.
    "CREATE TABLE issue_views (url TEXT PRIMARY KEY, data TEXT NOT NULL, fetched_at TEXT NOT NULL);",
    // The Jira issue an item was made from, by its address, and why a linked issue could not be closed on completion.
    "ALTER TABLE queue_items ADD COLUMN jira_url TEXT;
     ALTER TABLE queue_items ADD COLUMN issue_error TEXT;",
    // Which issues of a Jira project are listed (jira/filters.rs `IssueFilters`); an empty column filters nothing.
    "ALTER TABLE jira_projects ADD COLUMN epic_key TEXT NOT NULL DEFAULT '';
     ALTER TABLE jira_projects ADD COLUMN epic_title TEXT NOT NULL DEFAULT '';
     ALTER TABLE jira_projects ADD COLUMN search_term TEXT NOT NULL DEFAULT '';
     ALTER TABLE jira_projects ADD COLUMN label TEXT NOT NULL DEFAULT '';
     ALTER TABLE jira_projects ADD COLUMN jql TEXT NOT NULL DEFAULT '';",
    // The messages each Slack message forwards (db/slack_messages.rs `ForwardedSlackMessage`), as a JSON array.
    // `forwards_missing`: the thread was saved before, when a message that only forwards another was left out, so its
    // messages are read from Slack once more (src-tauri/src/slack/poll.rs `add_missing_forwards`).
    "ALTER TABLE slack_messages ADD COLUMN forwarded TEXT NOT NULL DEFAULT '[]';
     ALTER TABLE slack_threads ADD COLUMN forwards_missing INTEGER NOT NULL DEFAULT 0;
     UPDATE slack_threads SET forwards_missing = 1;",
    // Why the triager found that an item cannot be completed on a GitHub runner; NULL when it can.
    "ALTER TABLE queue_items ADD COLUMN github_blocker TEXT;",
    // Each thread of a direct or group message gets its own tab, answered in the thread, beside the main tab that holds
    // the messages outside threads (src-tauri/src/slack/poll.rs `find_tab`). A main tab can start at the first message
    // of a thread, so a tab is keyed by whether it is a thread's too. Each direct message's tab that held everything
    // stays its main tab, the oldest open one, else the oldest ended one, even when a thread reply opened it; its other
    // tabs opened by a thread reply now answer in their thread.
    "CREATE TABLE slack_threads_new (id INTEGER PRIMARY KEY AUTOINCREMENT, channel TEXT NOT NULL, channel_name TEXT NOT NULL,
        thread_ts TEXT NOT NULL, reply_to TEXT NOT NULL, in_thread INTEGER NOT NULL, direct INTEGER NOT NULL, permalink TEXT NOT NULL,
        created_at TEXT NOT NULL, ended_at TEXT, triaged INTEGER NOT NULL DEFAULT 0, triage_error TEXT,
        unread INTEGER NOT NULL DEFAULT 0, agent_item INTEGER, seen_ts TEXT, mention_only INTEGER NOT NULL DEFAULT 0,
        forwards_missing INTEGER NOT NULL DEFAULT 0, UNIQUE (channel, thread_ts, in_thread));
    INSERT INTO slack_threads_new (id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at,
            ended_at, triaged, triage_error, unread, agent_item, seen_ts, mention_only, forwards_missing)
        SELECT id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at,
            ended_at, triaged, triage_error, unread, agent_item, seen_ts, mention_only, forwards_missing FROM slack_threads;
    DROP TABLE slack_threads;
    ALTER TABLE slack_threads_new RENAME TO slack_threads;
    UPDATE slack_threads SET in_thread = 0, reply_to = 'channel' WHERE id IN (SELECT (SELECT o.id FROM slack_threads o
        WHERE o.channel = d.channel AND o.direct = 1 ORDER BY o.ended_at IS NOT NULL, o.id LIMIT 1) FROM slack_threads d WHERE d.direct = 1);
    UPDATE slack_threads SET reply_to = 'thread' WHERE direct = 1 AND in_thread = 1;",
    // A conversation's items go straight to triage: those that waited for the user to add them now wait for a triager
    // (`untriaged`). The kind of item a conversation spawned is named for that.
    "UPDATE queue_items SET state = 'triaging' WHERE state = 'proposed' AND archived_at IS NULL;
     UPDATE queue_items SET spawn_kind = 'added' WHERE spawn_kind = 'proposed';",
    // Every branch an item has worked on, its current one too, so a pull request it opened from an earlier branch still
    // counts as its project's (db/agent_prs.rs, prHere.ts). The triggers record each value `queue_items.branch` takes.
    // Conversation 1969 opened a pull request before its first branch was kept; in another database the number and
    // branch do not match, so nothing is added there.
    "CREATE TABLE queue_item_branches (item_id INTEGER NOT NULL, branch TEXT NOT NULL, UNIQUE (item_id, branch));
     INSERT INTO queue_item_branches SELECT 1969, 'dlp-evo-sources-note'
        WHERE EXISTS (SELECT 1 FROM queue_items WHERE id = 1969 AND branch = 'dlp-data-conflicts');
     INSERT INTO queue_item_branches SELECT id, branch FROM queue_items WHERE branch IS NOT NULL;
     CREATE TRIGGER queue_item_branches_added AFTER INSERT ON queue_items WHEN NEW.branch IS NOT NULL BEGIN
        INSERT OR IGNORE INTO queue_item_branches VALUES (NEW.id, NEW.branch);
     END;
     CREATE TRIGGER queue_item_branches_changed AFTER UPDATE OF branch ON queue_items WHEN NEW.branch IS NOT NULL BEGIN
        INSERT OR IGNORE INTO queue_item_branches VALUES (NEW.id, NEW.branch);
     END;
     CREATE TRIGGER queue_item_branches_deleted AFTER DELETE ON queue_items BEGIN
        DELETE FROM queue_item_branches WHERE item_id = OLD.id;
     END;",
    // Runs on GitHub used the token of their project's account; they now have a choice of their own (accounts/github_runners.rs),
    // so each project fixed to a Claude account keeps it there.
    "INSERT OR IGNORE INTO settings (key, value)
        SELECT 'project_github_runner_account:' || p.id, COALESCE(NULLIF(account.value, ''), '@main') FROM projects p
        LEFT JOIN settings account ON account.key = 'project_account:' || p.id
        LEFT JOIN settings automatic ON automatic.key = 'project_automatic:' || p.id
        WHERE CASE WHEN automatic.value IS NULL THEN EXISTS (SELECT 1 FROM settings WHERE key = 'automatic' AND value = 'false')
                ELSE automatic.value <> '1' END
            AND NOT EXISTS (SELECT 1 FROM settings kinds, json_each(kinds.value) kind
                WHERE kinds.key = 'claude_account_kinds' AND kind.key = account.value AND kind.value = 'deepseek');",
    // The user pressed merge on the item's pull request and it merges once its checks pass with nothing more from
    // them (queue_item.rs `merge_requested`): `harness_wait` while Harness waits for the checks (prs.rs `wait_to_merge`),
    // `github_auto_merge` for GitHub's own auto-merge.
    "ALTER TABLE queue_items ADD COLUMN merge_requested TEXT;",
    // The Postgres database dropped with the server (db/servers.rs `Server::database`).
    "ALTER TABLE servers ADD COLUMN database TEXT;",
    // A server on a GitHub runner (db/runner_servers.rs): the run it is on, its address there, the name before
    // `.localhost` it opens at on this Mac, and whether the runner said it runs. NULL for a server on this Mac.
    "ALTER TABLE servers ADD COLUMN run_id TEXT;
     ALTER TABLE servers ADD COLUMN runner_address TEXT;
     ALTER TABLE servers ADD COLUMN host_name TEXT;
     ALTER TABLE servers ADD COLUMN runs_on_runner INTEGER NOT NULL DEFAULT 0;",
    // Why the item's worker stopped its automerge (`harness-command automerge stop`, cli/automerge.rs); NULL while it
    // was not stopped, or once the user turned automerge on again.
    "ALTER TABLE queue_items ADD COLUMN automerge_stop_reason TEXT;",
    // How far the user has read each Slack tab (db/slack_read.rs): Slack's own marker, and the newest message they
    // have had open in Harness, which is each tab's newest saved message when it had nothing unread. Whether a tab that
    // is not a thread's holds replies in the thread at its first message, which its channel's marker says nothing
    // about; not known for the tabs that follow a channel before, so they count as holding some.
    "ALTER TABLE slack_threads ADD COLUMN slack_read_ts TEXT;
     ALTER TABLE slack_threads ADD COLUMN harness_read_ts TEXT;
     ALTER TABLE slack_threads ADD COLUMN holds_thread_replies INTEGER NOT NULL DEFAULT 0;
     UPDATE slack_threads SET harness_read_ts = (SELECT MAX(ts) FROM slack_messages m WHERE m.thread_id = slack_threads.id) WHERE unread = 0;
     UPDATE slack_threads SET holds_thread_replies = 1 WHERE direct = 0 AND in_thread = 0 AND reply_to = 'channel';",
    // A timer that GitHub fires (db/github_timers.rs): its repository (NULL for this Mac), the names of the repository's
    // secrets its runs get as a JSON list, and the time zone of its cron string there. Then what waits: the repository
    // whose workflow still fires it after it moved away, whether it was deleted, how many changes no pull request
    // holds yet, the pull request that waits for its merge, and why the last try to open one failed.
    "ALTER TABLE timers ADD COLUMN repository TEXT;
     ALTER TABLE timers ADD COLUMN secrets TEXT NOT NULL DEFAULT '[]';
     ALTER TABLE timers ADD COLUMN timezone TEXT;
     ALTER TABLE timers ADD COLUMN leaving_repository TEXT;
     ALTER TABLE timers ADD COLUMN removed INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE timers ADD COLUMN unpublished_changes INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE timers ADD COLUMN pull_request TEXT;
     ALTER TABLE timers ADD COLUMN publish_error TEXT;",
    // Comment threads (db/comment_threads.rs): a Jira issue, GitHub issue or GitHub pull request that involves the
    // user, shown in its own tab in Collaborate and never to guests (src-tauri/src/comment_threads.rs). `source` is
    // `jira` or `github`, `place` the Jira project key or the repository as `owner/name`, `item` the issue key or
    // number, and `project` the Harness project it was found through. `read_at`: the comments created after it are
    // unread; an ended thread opens again when a comment from someone else is created after it. Comment times are UTC
    // in db.rs's `NOW` format, so they compare as text.
    "CREATE TABLE comment_threads (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, place TEXT NOT NULL,
        item TEXT NOT NULL, kind TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL, project TEXT NOT NULL,
        created_at TEXT NOT NULL, read_at TEXT, ended_at TEXT, UNIQUE (source, place, item));
    CREATE TABLE comment_thread_comments (thread_id INTEGER NOT NULL, comment_id TEXT NOT NULL, author TEXT NOT NULL,
        mine INTEGER NOT NULL, body TEXT NOT NULL, url TEXT NOT NULL, created_at TEXT NOT NULL,
        PRIMARY KEY (thread_id, comment_id));",
    // The comments on an item's pull request that were given to its worker (db/pr_comments.rs), so each goes once:
    // GitHub's node id of the inline comment, review or conversation comment.
    "CREATE TABLE pr_comments_handed_over (
        item_id INTEGER NOT NULL,
        comment_id TEXT NOT NULL,
        PRIMARY KEY (item_id, comment_id)
    );",
    // The queue's live items by project, for each project's count, and in queue order. Without them every read of either
    // goes through the archived items too, which are most of the table.
    "CREATE INDEX live_queue_items_by_project ON queue_items (project_id, state) WHERE archived_at IS NULL;
     CREATE INDEX live_queue_items_by_position ON queue_items (position) WHERE archived_at IS NULL;",
];
