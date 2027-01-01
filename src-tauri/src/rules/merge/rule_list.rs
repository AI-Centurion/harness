//! Rules text as a list of rules: a list line with its continuation lines is one rule; any other line, such as a
//! heading or a blank line, stands alone.

/// Splits `text` into rules, each with the ends of its lines trimmed, so trailing spaces never make two rules differ.
pub(super) fn split_rules(text: &str) -> Vec<String> {
    let mut rules: Vec<String> = Vec::new();
    let mut in_list_rule = false;
    for line in text.trim_end().lines().map(str::trim_end) {
        if in_list_rule && continues_rule(line) {
            let last = rules.last_mut().expect("a list rule was started");
            last.push('\n');
            last.push_str(line);
            continue;
        }
        in_list_rule = is_list_rule(line);
        rules.push(line.to_string());
    }
    rules
}

/// The text of `rules`, one after the other.
pub(super) fn join_rules(rules: &[String]) -> String {
    rules.join("\n")
}

/// Whether `rule` starts as an item of a Markdown list: `- `, `* `, `+ `, or a number with `. ` or `) `.
pub(super) fn is_list_rule(rule: &str) -> bool {
    if ["- ", "* ", "+ "].iter().any(|m| rule.starts_with(m)) {
        return true;
    }
    let digits = rule.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (rule[digits..].starts_with(". ") || rule[digits..].starts_with(") "))
}

/// Whether `line`, right after a list rule, belongs to it: a non-blank line that starts no other item or heading, or
/// an indented one, such as a nested list.
fn continues_rule(line: &str) -> bool {
    if line.is_empty() {
        return false;
    }
    line.starts_with([' ', '\t']) || !(is_list_rule(line) || line.starts_with('#'))
}
