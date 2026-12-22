//! Starting conversations, and watching each one start.

use super::*;

/// The persona every conversation runs as.
pub(super) const CONVERSATION_PERSONA: &str = "chat";

/// Conversations still in their first seconds, which `step` leaves alone while `watch_start` may move them to another model.
pub(super) static STARTING_TALKS: LazyLock<Mutex<std::collections::HashSet<i64>>> =
    LazyLock::new(Mutex::default);

/// The persona a conversation saved with persona `saved` runs as: the issue reporter stays one, any other runs as
/// CONVERSATION_PERSONA.
pub(super) fn conversation_persona(saved: Option<&str>) -> &'static str {
    if saved == Some(personas::ISSUE_REPORTER) {
        personas::ISSUE_REPORTER
    } else {
        CONVERSATION_PERSONA
    }
}

/// Starts a conversation in project `project` whose first message is `text` with `images`: a row in state `talking`
/// and a `claude` of its own, outside the queue and its limit, as CONVERSATION_PERSONA; `persona` may
/// name it, or `researcher` or `actor` (the two it replaced), or be empty or None. Returns the row.
pub fn start_conversation(
    app: &AppHandle,
    project: &str,
    text: &str,
    images: &[String],
    model: Option<&str>,
    persona: Option<&str>,
) -> Result<QueueItem, String> {
    if !matches!(
        persona.unwrap_or(""),
        "" | CONVERSATION_PERSONA | "researcher" | "actor"
    ) {
        return Err(format!(
            "A conversation cannot run as {}.",
            persona.unwrap_or("")
        ));
    }
    let m = match model {
        None => 0,
        Some(name) => tmux::MODELS
            .iter()
            .position(|x| *x == name)
            .ok_or_else(|| format!("There is no model called {name}."))?,
    };
    begin(app, project, text, images, m, CONVERSATION_PERSONA)
}

/// `start_conversation` once its arguments are checked: the row, then its `claude` on tmux::MODELS[m] as `persona`.
pub(super) fn begin(
    app: &AppHandle,
    project: &str,
    text: &str,
    images: &[String],
    m: usize,
    persona: &str,
) -> Result<QueueItem, String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| {
        db::add_conversation(c, project, text, images, persona)
    })?;
    with_db(&db, |c| db::add_event(c, item.id, "action", Some("add")))?;
    STARTING_TALKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(item.id);
    if let Err(e) = talk(app, item.id, m) {
        STARTING_TALKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&item.id);
        remove_worker_files(app, item.id);
        with_db(&db, |c| db::archive_queue_item(c, item.id, false))?;
        return Err(e);
    }
    with_db(&db, |c| db::queue_item(c, item.id))
}

/// Starts conversation `id`'s `claude` on tmux::MODELS[m], records its pane, then watches its first seconds.
pub(super) fn talk(app: &AppHandle, id: i64, m: usize) -> Result<(), String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let project = projects
        .iter()
        .find(|p| p.id == item.project_id)
        .ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let data = data_dir(app)?;
    let account = with_db(&db, |c| accounts::pick(c, project.choice()))?;
    let login = accounts::login(&db, &account)?;
    let name = name_agent(&db, id)?;

    let global = with_db(&db, crate::commands::settings::read_settings)?.rules;
    let rules = [
        global.trim(),
        crate::commands::terminals::worker_rules(app, project)?.trim(),
        tmux::secrets_rules().trim(),
        queue_link_rules().trim(),
        conversation_rules(
            id,
            tmux::MODELS[m] == "fable",
            app.try_state::<crate::tools::Tools>().is_some(),
            &project.id,
        )
        .trim(),
        crate::names::rule(&name).trim(),
    ]
    .iter()
    .filter(|r| !r.is_empty())
    .copied()
    .collect::<Vec<_>>()
    .join("\n\n");
    let rules = tmux::write_rules(
        &data,
        &format!("worker-rules-{id}.md"),
        &format!("{rules}\n"),
    )?
    .ok_or("The conversation has no rules.")?;
    let mut prompt = item.text.trim().to_string();
    if !item.images.is_empty() {
        prompt.push_str("\n\nImages that come with it; Read each one:\n");
        item.images
            .iter()
            .for_each(|i| prompt.push_str(&format!("- {i}\n")));
    }

    let session_id = uuid::Uuid::new_v4().to_string();
    let mut command = claude_command(
        app,
        &session_id,
        &rules,
        item.persona.as_deref(),
        Some(tmux::MODELS[m]),
        true,
    )?;
    if m + 1 < tmux::MODELS.len() {
        command += &format!(" --fallback-model {}", tmux::MODELS[m + 1..].join(","));
    }

    save_launch(&data, id, &command)?;
    let pane = start_session(
        app,
        &format!("queue-talk-{id}-{}", tmux::MODELS[m]),
        &folder,
        &login,
        &command,
        &prompt,
    )?;
    let old = item.worker_pane;
    if !with_db(&db, |c| {
        db::set_talking(c, id, &pane, &session_id, tmux::MODELS[m])
    })? {
        // The user ended the conversation while it started.
        let _ = tmux::kill_pane(&pane);
        remove_worker_files(app, id);
        STARTING_TALKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        return Ok(());
    }
    with_db(&db, |c| db::set_agent_session(c, &name, &session_id))?;
    // A conversation started again on the same model keeps its handle.
    if let Some(old) = old.filter(|o| *o != pane) {
        let _ = tmux::kill_pane(&old);
    }
    let app = app.clone();
    std::thread::spawn(move || watch_start(&app, id, &pane, m));
    Ok(())
}

/// How long a conversation's start is watched for a model it cannot use.
pub(super) const TALK_START: Duration = Duration::from_secs(30);

/// Watches a conversation's first seconds: if its pane closes or shows that the model cannot be used, it starts again
/// on the next model of tmux::MODELS, as the triager does.
/// shortcut: reads the screen for the triager's phrases for 30 s only, so a reply that quotes one of them moves the
/// conversation too, and a model that runs out later stays; read the transcript's API errors if either happens.
pub(super) fn watch_start(app: &AppHandle, id: i64, pane: &str, m: usize) {
    let until = Instant::now() + TALK_START;
    let failed = loop {
        std::thread::sleep(Duration::from_secs(3));
        let lines = if crate::agent::is_json(pane) {
            crate::agent::screen_lines(pane)
        } else {
            tmux::screen_lines(pane)
        };
        match lines {
            Err(_) => break true,
            Ok(lines) if model_unavailable(&lines.join("\n")) => break true,
            Ok(_) if Instant::now() >= until => break false,
            Ok(_) => {}
        }
    };
    if failed && m + 1 < tmux::MODELS.len() {
        if let Err(e) = talk(app, id, m + 1) {
            eprintln!("queue: conversation {id}: {e}");
        } else {
            return;
        }
    }
    STARTING_TALKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
}
