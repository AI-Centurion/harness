//! An agent's open permission requests and questions, and answering them.

use super::*;

/// The open requests of agent `handle`, reading its outbox from the saved offset and saving the new one.
pub fn pending(c: &Connection, handle: &str) -> Result<Vec<Request>, String> {
    let (offset, answered) = crate::db::agent_state(c, handle)?;
    let mut f = match std::fs::File::open(outbox(handle)?) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = vec![];
    f.seek(SeekFrom::Start(offset))
        .and_then(|_| f.read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    let out = read(&bytes, offset, &answered);
    if out.offset != offset {
        crate::db::set_agent_offset(c, handle, out.offset)?;
    }
    Ok(out.requests)
}

/// Starts agent `handle`'s record afresh after a (re)start: no answered requests, and reading from the outbox's end,
/// as a request of an earlier process can no longer be answered.
pub fn reset(c: &Connection, handle: &str) -> Result<(), String> {
    let len = std::fs::metadata(outbox(handle)?)
        .map(|m| m.len())
        .unwrap_or(0);
    crate::db::reset_agent(c, handle, len)
}

/// Whether the outbox's last turn ended with a `result`: false when a turn was cut off mid-way. Messages that are part
/// of no turn, such as a usage reading or a list of commands, can follow the `result`.
// shortcut: reads the whole outbox, once per restart; read its tail if outboxes grow large.
pub fn ended(handle: &str) -> bool {
    let Ok(bytes) = outbox(handle).and_then(|p| std::fs::read(p).map_err(|e| e.to_string())) else {
        return true;
    };
    let messages = bytes
        .split(|b| *b == b'\n')
        .rev()
        .filter_map(|l| serde_json::from_slice::<Value>(l).ok());
    let mut turns = messages.filter(|v| {
        matches!(
            v["type"].as_str(),
            Some("result" | "assistant" | "user" | "control_request")
        ) || v["subtype"] == "init"
    });
    turns.next().is_none_or(|v| v["type"] == "result")
}

/// The last lines of the agent's output and errors, or an error once it has ended; `queue::watch_start` reads them
/// for a model that cannot be used, as it reads a terminal's screen.
pub fn screen_lines(handle: &str) -> Result<Vec<String>, String> {
    if !alive(handle) {
        return Err("This agent is no longer running.".into());
    }
    let dir = dir(handle)?;
    let tail = |f: &str| {
        std::fs::read_to_string(dir.join(f))
            .unwrap_or_default()
            .lines()
            .rev()
            .take(20)
            .map(String::from)
            .collect::<Vec<_>>()
    };
    Ok([tail("stderr.log"), tail("outbox.jsonl")].concat())
}

/// The `control_response` that answers request `r`: for AskUserQuestion the answers (`picks` from 1, a pick past the
/// last choice meaning `text`), each keyed by its question's text, multiple picks joined with ", "; for a permission,
/// pick 1 allows the tool as asked and any other denies it.
pub fn answer_input(r: &Request, answers: &[crate::tmux::Answer]) -> Result<ClaudeInput, String> {
    let req = ToolPermissionRequest {
        tool_name: r.tool.clone(),
        input: r.input.clone(),
        permission_suggestions: vec![],
        blocked_path: None,
        decision_reason: None,
        tool_use_id: None,
        non_blocking: None,
    };
    let first = answers.first().ok_or("Pick an answer.")?;
    if r.tool != "AskUserQuestion" {
        return Ok(ClaudeInput::ControlResponse(match first.picks.first() {
            Some(1) => req.allow(&r.id),
            _ => req.deny("The user said no.", &r.id),
        }));
    }
    let questions = r.input["questions"]
        .as_array()
        .ok_or("The question has no questions.")?;
    if answers.len() != questions.len() {
        return Err("Pick an answer for every question.".into());
    }
    let mut by_index = std::collections::HashMap::new();
    for (i, (q, a)) in questions.iter().zip(answers).enumerate() {
        let labels: Vec<&str> = q["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| o["label"].as_str())
            .collect();
        let picked = a
            .picks
            .iter()
            .map(|n| {
                match (
                    labels.get(usize::from(*n).wrapping_sub(1)),
                    a.text.as_deref().map(str::trim),
                ) {
                    (Some(l), _) => Ok(*l),
                    (None, Some(t)) if !t.is_empty() => Ok(t),
                    _ => Err("Pick an answer for every question.".to_string()),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        if picked.is_empty() {
            return Err("Pick an answer for every question.".into());
        }
        by_index.insert(i, picked.join(", "));
    }
    req.answer_questions(&by_index, &r.id)
        .map(ClaudeInput::ControlResponse)
        .map_err(|e| e.to_string())
}

/// The question the page shows for agent `handle`, None when it waits on nothing: its oldest open request, the one
/// `answer` answers. Claude can make several AskUserQuestion calls in one turn, each a request of its own, and the
/// transcript's newest would be sent answers meant for this one.
pub fn waiting(c: &Connection, handle: &str) -> Result<Option<crate::sessions::Asked>, String> {
    Ok(pending(c, handle)?.first().map(asked))
}

/// Answers agent `handle`'s oldest open request with `answers` (see `answer_input`) and records it as answered.
// shortcut: answers the oldest open request, which is the one the page shows (`waiting`); send its id from the page
// if the page ever shows them all at once.
pub fn answer(c: &Connection, handle: &str, answers: &[crate::tmux::Answer]) -> Result<(), String> {
    let r = pending(c, handle)?
        .into_iter()
        .next()
        .ok_or("The question is no longer open.")?;
    write(handle, &answer_input(&r, answers)?)?;
    crate::db::agent_answered(c, handle, &r.id)
}

/// The oldest open request as a question for the page: AskUserQuestion's own questions, or for a permission one
/// question with Yes and No, answered like a terminal dialog (`screen`).
pub fn asked(r: &Request) -> crate::sessions::Asked {
    use crate::sessions::{Ask, Asked, Choice};
    if r.tool == "AskUserQuestion" {
        if let Ok(questions) = serde_json::from_value::<Vec<Ask>>(r.input["questions"].clone()) {
            return Asked {
                time: String::new(),
                questions,
                screen: false,
            };
        }
    }
    let summary = ["command", "file_path", "url", "pattern", "description"]
        .iter()
        .find_map(|k| r.input[*k].as_str())
        .map_or_else(|| r.input.to_string(), String::from);
    let choice = |l: &str| Choice {
        label: l.into(),
        description: String::new(),
    };
    let ask = Ask {
        question: format!("Claude wants to use {}: {summary}", r.tool),
        header: "Permission".into(),
        options: vec![choice("Yes"), choice("No")],
        multi_select: false,
    };
    Asked {
        time: String::new(),
        questions: vec![ask],
        screen: true,
    }
}
