//! Slack's message markup as plain text to read: `<@U1>` as `@name`, `<!subteam^S1|@team>` as `@team`, `<#C1|general>`
//! as `#general`, `<https://x|label>` as `label`, and `&lt;` `&gt;` `&amp;` as the characters they stand for.

/// `text` on one line, with each run of spaces and line breaks as one space.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` with each `<…>` written out; `name` gives a user's name for an ID.
pub fn readable(text: &str, name: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(len) = rest[start..].find('>') else {
            break;
        };
        out += &rest[..start];
        out += &tag(&rest[start + 1..start + len], name);
        rest = &rest[start + len + 1..];
    }
    out += rest;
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
    if label.is_empty() {
        target.to_string()
    } else {
        label.to_string()
    }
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

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
