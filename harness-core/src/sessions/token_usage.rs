//! The tokens and tool calls a session used.

use super::*;

/// What a session used, from its transcript and those in its `subagents` folder (`usage`).
#[derive(Default, Debug, PartialEq)]
pub struct Usage {
    /// The session's newest model.
    pub model: Option<String>,
    /// Input, output, cache-read and cache-write tokens.
    pub tokens: [u64; 4],
    /// Seconds mid-turn: from each prompt to the last answer before the next.
    pub agent_secs: f64,
    /// Calls by tool and, for Bash, by program (the command's first word after any `NAME=value`; empty for other tools).
    pub tools: BTreeMap<(String, String), i64>,
}

/// What session `id` in `dir` used, with the tokens and tool calls of its `subagents` transcripts; their time falls inside its turns.
pub fn usage(dir: &Path, id: &str) -> Usage {
    let mut u = Usage::default();
    let mut seen = HashSet::new();
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool. Harness no longer shows
    // them, but older transcripts and sessions started outside Harness still have one, and their tokens count here.
    let agents = std::fs::read_dir(dir.join(id).join("subagents"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    let logs = std::iter::once(dir.join(format!("{id}.jsonl")))
        .chain(agents.filter(|p| p.extension().is_some_and(|e| e == "jsonl")));
    for (n, log) in logs.enumerate() {
        let Ok(text) = std::fs::read_to_string(&log) else {
            continue;
        };
        add_usage(
            &mut u,
            text.lines().filter_map(|l| serde_json::from_str(l).ok()),
            n == 0,
            &mut seen,
        );
    }
    u
}

pub(super) fn add_usage(
    u: &mut Usage,
    lines: impl Iterator<Item = Value>,
    main: bool,
    seen: &mut HashSet<String>,
) {
    let (mut start, mut last) = (None::<f64>, None::<f64>);
    for v in lines {
        let at = v["timestamp"].as_str().and_then(unix_secs);
        if is_answer(&v) {
            last = at.or(last);
            add_answer(u, &v, main, seen);
        }
        if main && is_prompt(&v) {
            u.agent_secs += time_turn(start, last);
            (start, last) = (at, None);
        }
    }
    u.agent_secs += time_turn(start, last);
}

/// Whether record `v` is an answer from a real model, not a notice Claude Code writes as model `<synthetic>`.
pub(super) fn is_answer(v: &Value) -> bool {
    v["type"] == "assistant"
        && !v["message"]["model"]
            .as_str()
            .is_some_and(|m| m.starts_with('<'))
}

/// Adds answer `v`'s tokens, model (for the `main` transcript) and tool calls to `u`, counting what `seen` holds once.
pub(super) fn add_answer(u: &mut Usage, v: &Value, main: bool, seen: &mut HashSet<String>) {
    let m = &v["message"];
    // Claude Code writes each content block of one answer as its own record, each with the answer's usage.
    if m["usage"].is_object()
        && seen.insert(format!(
            "{}/{}",
            m["id"].as_str().unwrap_or_default(),
            v["requestId"].as_str().unwrap_or_default()
        ))
    {
        add_tokens(&mut u.tokens, &m["usage"]);
    }
    if main && v["isSidechain"] != true {
        u.model = m["model"].as_str().map(String::from).or(u.model.take());
    }
    add_tool_calls(&mut u.tools, &m["content"], seen);
}

/// Adds an answer's `usage` to the input, output, cache-read and cache-write `tokens`.
pub(super) fn add_tokens(tokens: &mut [u64; 4], usage: &Value) {
    for (t, k) in tokens.iter_mut().zip([
        "input_tokens",
        "output_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ]) {
        *t += usage[k].as_u64().unwrap_or(0);
    }
}

/// Adds the tool calls in an answer's `content` to `tools`, by tool and program, counting each call `seen` holds once.
pub(super) fn add_tool_calls(
    tools: &mut BTreeMap<(String, String), i64>,
    content: &Value,
    seen: &mut HashSet<String>,
) {
    for b in content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "tool_use")
    {
        if !seen.insert(b["id"].as_str().unwrap_or_default().to_string()) {
            continue;
        }
        *tools
            .entry((
                b["name"].as_str().unwrap_or_default().to_string(),
                name_bash_program(b).to_string(),
            ))
            .or_default() += 1;
    }
}

/// The program a Bash call `b` runs: its command's first word after any `NAME=value`; empty for other tools.
pub(super) fn name_bash_program(b: &Value) -> &str {
    if b["name"] != "Bash" {
        return "";
    }
    b["input"]["command"]
        .as_str()
        .and_then(|c| c.split_whitespace().find(|w| !w.contains('=')))
        .unwrap_or_default()
}

/// Whether record `v` is a prompt typed in the main conversation, not a tool result or Claude Code's own text.
pub(super) fn is_prompt(v: &Value) -> bool {
    let content = &v["message"]["content"];
    v["type"] == "user"
        && v["isMeta"] != true
        && v["isSidechain"] != true
        && (content.as_str().is_some_and(|c| !c.starts_with('<'))
            || content
                .as_array()
                .is_some_and(|b| b.iter().any(|b| b["type"] == "text")))
}

/// The seconds of a turn from its prompt at `start` to its last answer at `last`; none before the first prompt or with no answer.
pub(super) fn time_turn(start: Option<f64>, last: Option<f64>) -> f64 {
    start.zip(last).map_or(0.0, |(s, l)| (l - s).max(0.0))
}

/// The unix time of a UTC time such as `2026-12-06T12:34:56.789Z`, by Howard Hinnant's `days_from_civil`.
pub fn unix_secs(t: &str) -> Option<f64> {
    let num = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let secs: f64 = t.get(17..)?.trim_end_matches('Z').parse().ok()?;
    Some(
        ((era * 146_097 + doe - 719_468) * 86_400 + num(11..13)? * 3600 + num(14..16)? * 60) as f64
            + secs,
    )
}
