//! Slack's message markup as plain text to read: `<@U1>` and a bare `@U1` as `@name`, `<!subteam^S1|@team>` as
//! `@team`, `<#C1|general>` as `#general`, `<https://x|label>` as `label (https://x)`, and `&lt;` `&gt;` `&amp;` as the
//! characters they stand for.

/// `text` on one line, with each run of spaces and line breaks as one space.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` with each `<…>` and each bare `@U…` written out; `name` gives a user's name for an ID.
pub fn readable(text: &str, name: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(len) = rest[start..].find('>') else {
            break;
        };
        out += &bare_mentions(&rest[..start], name);
        out += &tag(&rest[start + 1..start + len], name);
        rest = &rest[start + len + 1..];
    }
    out += &bare_mentions(rest, name);
    unescape(&out)
}

/// One `<…>`, without its brackets, as text.
fn tag(inner: &str, name: &mut dyn FnMut(&str) -> String) -> String {
    let (target, label) = inner.split_once('|').unwrap_or((inner, ""));
    if let Some(user) = target.strip_prefix('@') {
        return format!(
            "@{}",
            if label.is_empty() {
                name(user)
            } else {
                label.to_string()
            }
        );
    }
    if let Some(channel) = target.strip_prefix('#') {
        return format!("#{}", if label.is_empty() { channel } else { label });
    }
    if let Some(special) = target.strip_prefix('!') {
        return special_mention(special, label);
    }
    link(target, label)
}

/// A link: the address alone when the label only repeats it, else the label then the address, so it can be opened.
fn link(target: &str, label: &str) -> String {
    let shown = target.strip_prefix("mailto:").unwrap_or(target);
    let bare = shown
        .split_once("://")
        .map_or(shown, |(_, rest)| rest)
        .trim_end_matches('/');
    if label.is_empty() || label == bare || label == shown {
        return shown.to_string();
    }
    format!("{label} ({shown})")
}

/// `<!here>`, `<!channel>`, `<!subteam^S1|@team>`, `<!date^…|fallback>`.
fn special_mention(special: &str, label: &str) -> String {
    if !label.is_empty() {
        return label.to_string();
    }
    match special.split_once('^') {
        Some((_, id)) => format!("@{id}"),
        None => format!("@{special}"),
    }
}

/// `text` with each `@` followed by a user ID, outside `<…>`, as `@name`: some apps and forwarded messages carry
/// mentions as plain text.
fn bare_mentions(text: &str, name: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let after = &rest[at + 1..];
        let len = after
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit()))
            .unwrap_or(after.len());
        let starts_word = !rest[..at].ends_with(|c: char| c.is_alphanumeric());
        out += &rest[..=at];
        if starts_word && is_user_id(&after[..len]) {
            out += &name(&after[..len]);
            rest = &after[len..];
        } else {
            rest = after;
        }
    }
    out + rest
}

/// Whether `s`, a run of capitals and digits, looks like a Slack user ID: `U` or `W` then at least eight more, one
/// of them a digit, so a shouted word such as `@UNITEDSTATES` is left alone.
fn is_user_id(s: &str) -> bool {
    s.len() >= 9
        && (s.starts_with('U') || s.starts_with('W'))
        && s[1..].bytes().any(|b| b.is_ascii_digit())
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
