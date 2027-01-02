//! Parting an email's own text from the earlier emails quoted under it.

/// The email's own text, and what it quotes. A forwarded email quotes nothing: what it passes on is its point.
pub fn split(subject: &str, text: &str) -> (String, String) {
    let lines: Vec<&str> = text.lines().collect();
    let start = if is_forwarded(subject) { None } else { header_start(&lines).or_else(|| marked_start(&lines)) };
    let (own, quoted) = lines.split_at(start.unwrap_or(lines.len()));
    let (own, quoted) = (own.join("\n").trim().to_string(), quoted.join("\n").trim().to_string());
    // With nothing of its own, the quote is all there is to read.
    if own.is_empty() {
        (quoted, String::new())
    } else {
        (own, quoted)
    }
}

fn is_forwarded(subject: &str) -> bool {
    let subject = subject.trim().to_ascii_lowercase();
    subject.starts_with("fwd:") || subject.starts_with("fw:")
}

/// Where Outlook's header of the earlier email starts: its From, with the date and the subject in the lines after.
fn header_start(lines: &[&str]) -> Option<usize> {
    let is_header = |i: usize| {
        let after = &lines[i + 1..lines.len().min(i + 6)];
        let has = |names: [&str; 2]| after.iter().any(|l| names.iter().any(|n| l.trim_start_matches('*').starts_with(n)));
        lines[i].trim_start_matches('*').starts_with("From:") && has(["Sent:", "Date:"]) && has(["Subject:", "*Subject"])
    };
    let original = |line: &str| line.trim().trim_matches('-').trim() == "Original Message" && line.contains("--");
    (0..lines.len()).find(|&i| original(lines[i]) || is_header(i))
}

/// Where the lines marked with `>` that end the email start, with the line that says who wrote them. Answers written
/// between quoted lines stay in the text.
fn marked_start(lines: &[&str]) -> Option<usize> {
    let is_marked = |line: &str| line.starts_with('>');
    let unmarked = lines.iter().rposition(|l| !is_marked(l) && !l.trim().is_empty());
    let first = unmarked.map_or(0, |i| i + 1);
    lines[first..].iter().any(|l| is_marked(l)).then(|| unmarked.and_then(|last| attribution_start(lines, last)).unwrap_or(first))
}

/// Where "On 3 May, Maria Smith <maria@…> wrote:" starts, when it ends at the line `last`: some programs wrap it.
fn attribution_start(lines: &[&str], last: usize) -> Option<usize> {
    if !lines[last].trim_end().ends_with(':') {
        return None;
    }
    let start = (last.saturating_sub(2)..=last).rev().find(|&i| lines[i].starts_with("On ")).unwrap_or(last);
    // Not "See the numbers below:", which is the email's own.
    lines[start..=last].iter().any(|l| l.contains('@') || l.contains(|c: char| c.is_ascii_digit())).then_some(start)
}

#[cfg(test)]
mod tests {
    use super::split;

    fn parts(text: &str) -> (String, String) {
        split("Re: Lease", text)
    }

    #[test]
    fn what_ends_the_email_marked_is_quoted_with_the_line_that_says_who_wrote_it() {
        assert_eq!(parts("Yes, fine.\n\nOn 3 May Maria wrote:\n> Is it?\n>\n> Maria\n"), ("Yes, fine.".into(), "On 3 May Maria wrote:\n> Is it?\n>\n> Maria".into()));
        assert_eq!(parts("Yes.\nOn Mon, 3 May 2027 at 10:05, Maria Smith\n<maria@oak.example> wrote:\n\n> Is it?").1, "On Mon, 3 May 2027 at 10:05, Maria Smith\n<maria@oak.example> wrote:\n\n> Is it?");
        assert_eq!(parts("The terms, as agreed:\n> Two months").0, "The terms, as agreed:");
    }

    #[test]
    fn answers_between_quoted_lines_stay() {
        let text = "> Is it ready?\nYes.\n> And signed?\nNo.";
        assert_eq!(parts(text), (text.into(), String::new()));
    }

    #[test]
    fn outlook_s_header_starts_the_quote() {
        let quoted = "From: Will <will@acme.example>\nSent: Monday\nTo: Maria\nSubject: Lease\n\nIs it ready?";
        assert_eq!(parts(&format!("Yes.\n\n{quoted}")), ("Yes.".into(), quoted.into()));
        assert_eq!(parts("Yes.\n-----Original Message-----\nIs it?").0, "Yes.");
    }

    #[test]
    fn a_forwarded_email_and_one_that_only_quotes_show_in_full() {
        let text = "See this.\n\nFrom: Will\nSent: Monday\nSubject: Lease\n\nReady.";
        assert_eq!(split("FW: Lease", text), (text.into(), String::new()));
        assert_eq!(parts("> Is it?"), ("> Is it?".into(), String::new()));
        assert_eq!(parts(""), (String::new(), String::new()));
    }
}
