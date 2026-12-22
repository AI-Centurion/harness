//! The one-line summaries of an archived item's times and token use.

use super::*;

/// The times of a group's items added together.
pub(super) fn sum_times<'a>(ts: impl Iterator<Item = &'a Times>) -> Times {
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
pub(super) fn sum_usage<'a>(us: impl Iterator<Item = &'a ItemUsage>) -> ItemUsage {
    let mut s = ItemUsage::default();
    for u in us {
        for m in u
            .models
            .iter()
            .filter(|m| !s.models.contains(m))
            .collect::<Vec<_>>()
        {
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
pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A count of tokens as a short number: 950, 12k, 3.4M.
pub(super) fn tokens(n: i64) -> String {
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
pub(super) fn span(s: f64) -> String {
    let m = (s / 60.0).round() as i64;
    if s < 60.0 {
        return format!("{} s", s.round() as i64);
    }
    if m < 60 {
        return format!("{m} min");
    }
    if m < 24 * 60 {
        return if m % 60 > 0 {
            format!("{} h {} min", m / 60, m % 60)
        } else {
            format!("{} h", m / 60)
        };
    }
    let h = (m as f64 / 60.0).round() as i64;
    if h % 24 > 0 {
        format!("{} d {} h", h / 24, h % 24)
    } else {
        format!("{} d", h / 24)
    }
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
pub(super) fn format_nonzero_span(label: &str, secs: f64) -> Option<String> {
    (secs != 0.0).then(|| format!("{label} {}", span(secs)))
}

/// How many questions, and the span of each: `2 questions (30 s, 10 min)`; none without questions.
pub(super) fn format_questions(questions: &[f64]) -> Option<String> {
    let each: Vec<String> = questions.iter().map(|&q| span(q)).collect();
    (!each.is_empty()).then(|| {
        format!(
            "{} ({})",
            plural(each.len(), "question", "questions"),
            each.join(", ")
        )
    })
}

/// The GitHub Actions time over its runs, and how many failed; none without runs.
pub(super) fn format_checks(t: &Times) -> Option<String> {
    let runs = plural(t.checks_runs as usize, "run", "runs");
    let failed = if t.checks_failed != 0 {
        format!(", {} failed", t.checks_failed)
    } else {
        String::new()
    };
    (t.checks_runs != 0).then(|| format!("checks {} over {runs}{failed}", span(t.checks)))
}

/// The user's actions by kind, `your actions: add 1, merge 1`; none without actions.
pub(super) fn format_actions(touches: &std::collections::BTreeMap<String, i64>) -> Option<String> {
    let each: Vec<String> = touches.iter().map(|(k, n)| format!("{k} {n}")).collect();
    (!each.is_empty()).then(|| format!("your actions: {}", each.join(", ")))
}

/// What an item or group used, as one line; empty when nothing was recorded.
pub fn usage_line(u: &ItemUsage) -> String {
    if u.sessions == 0 {
        return String::new();
    }
    let t = format!(
        "tokens in {}, out {}, cache read {}, cache write {}",
        tokens(u.input),
        tokens(u.output),
        tokens(u.cache_read),
        tokens(u.cache_write)
    );
    let parts = [
        u.models.join(", "),
        format!(
            "agent {} over {}",
            span(u.agent_secs),
            plural(u.sessions as usize, "session", "sessions")
        ),
        t,
    ];
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}
