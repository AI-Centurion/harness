//! An HTML email as plain text: its words with their line breaks, and a `>` before each line of a quoted email.

/// Elements whose content is not shown.
const UNSEEN: [&str; 4] = ["head", "style", "script", "title"];
/// Elements that start and end on a line of their own.
const LINES: [&str; 15] = ["div", "tr", "table", "li", "ul", "ol", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "section", "center"];
/// Characters newsletters pad their preview with, which take no space.
const INVISIBLE: [char; 7] = ['\u{200b}', '\u{200c}', '\u{200d}', '\u{feff}', '\u{34f}', '\u{ad}', '\u{2060}'];

pub fn to_text(html: &str) -> String {
    let mut text = Text::default();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.add(&decode_entities(&rest[..start]));
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        // A `<` that starts no tag is text.
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            text.add("<");
            rest = &rest[1..];
            continue;
        }
        let end = tag_end(rest);
        let tag = &rest[1..end];
        rest = rest.get(end + 1..).unwrap_or("");
        let closing = tag.starts_with('/');
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        if UNSEEN.contains(&name.as_str()) && !closing {
            rest = after_closing(rest, &name);
            continue;
        }
        text.tag(&name, closing);
    }
    text.add(&decode_entities(rest));
    text.finish()
}

/// Where the tag `html` starts with ends; a `>` inside a quoted attribute does not end it.
fn tag_end(html: &str) -> usize {
    let mut quoted = None;
    for (i, c) in html.char_indices() {
        match (quoted, c) {
            (None, '>') => return i,
            (None, '"' | '\'') => quoted = Some(c),
            (Some(q), c) if c == q => quoted = None,
            _ => {}
        }
    }
    html.len()
}

/// What follows `</name>`; nothing when it is never closed.
fn after_closing<'a>(html: &'a str, name: &str) -> &'a str {
    let closing = format!("</{name}");
    // ASCII only changes case, so the positions are the same in both.
    match html.to_ascii_lowercase().find(&closing) {
        Some(at) => html[at..].split_once('>').map_or("", |(_, after)| after),
        None => "",
    }
}

#[derive(Default)]
struct Text {
    lines: Vec<String>,
    line: String,
    quotes: usize,
}

impl Text {
    /// Adds words, each run of spaces and line breaks as one space.
    fn add(&mut self, words: &str) {
        for c in words.chars().filter(|c| !INVISIBLE.contains(c)) {
            if !c.is_whitespace() {
                self.line.push(c);
            } else if !self.line.is_empty() && !self.line.ends_with(' ') {
                self.line.push(' ');
            }
        }
    }

    fn tag(&mut self, name: &str, closing: bool) {
        match name {
            "br" => self.end_line(),
            "p" => self.start_paragraph(),
            "blockquote" => {
                self.start_line();
                self.quotes = if closing { self.quotes.saturating_sub(1) } else { self.quotes + 1 };
            }
            "td" | "th" => self.add(" "),
            _ if LINES.contains(&name) => {
                self.start_line();
                if name == "li" && !closing {
                    self.line.push_str("• ");
                }
            }
            _ => {}
        }
    }

    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        self.lines.push(format!("{}{}", "> ".repeat(self.quotes), line.trim_end()));
    }

    fn start_line(&mut self) {
        if !self.line.trim().is_empty() {
            self.end_line();
        }
        self.line.clear();
    }

    fn start_paragraph(&mut self) {
        self.start_line();
        self.end_line();
    }

    /// The lines, with never more than one blank line in a row.
    fn finish(mut self) -> String {
        self.start_line();
        let is_blank = |line: &str| line.trim_matches(['>', ' ']).is_empty();
        let mut text: Vec<&str> = Vec::new();
        for line in &self.lines {
            if !is_blank(line) || text.last().is_some_and(|before| !is_blank(before)) {
                text.push(line.trim_end());
            }
        }
        text.join("\n").trim().to_string()
    }
}

/// `&amp;` and the like as the characters they stand for; an unknown one stays as it is.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest[1..].split_once(';').map(|(name, _)| name).filter(|name| name.len() <= 8);
        match entity.and_then(|name| Some((name, character(name)?))) {
            Some((name, c)) => {
                out.push(c);
                rest = &rest[name.len() + 2..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

fn character(entity: &str) -> Option<char> {
    if let Some(number) = entity.strip_prefix('#') {
        let hex = number.strip_prefix(['x', 'X']);
        return hex.map_or_else(|| number.parse().ok(), |h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32);
    }
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "bull" => '•',
        "middot" => '·',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "euro" => '€',
        "pound" => '£',
        "deg" => '°',
        "eacute" => 'é',
        "egrave" => 'è',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "auml" => 'ä',
        "szlig" => 'ß',
        "ntilde" => 'ñ',
        "zwnj" => '\u{200c}',
        "zwj" => '\u{200d}',
        "shy" => '\u{ad}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::to_text;

    #[test]
    fn keeps_the_words_and_their_lines() {
        assert_eq!(to_text("<html><head><title>x</title><style>p{}</style></head><body><p>Hi&nbsp;Will,</p>\n<p>The <b>lease</b><br>is\n ready.</p></body></html>"), "Hi Will,\n\nThe lease\nis ready.");
        assert_eq!(to_text("<div>One</div><div>Two</div><ul><li>A</li><li>B</li></ul>"), "One\nTwo\n• A\n• B");
        assert_eq!(to_text("<table><tr><td>Rent</td><td>£900</td></tr><tr><td>Due</td><td>1 May</td></tr></table>"), "Rent £900\nDue 1 May");
    }

    #[test]
    fn marks_a_quoted_email() {
        assert_eq!(to_text("Yes.<div>On Monday Will wrote:<br></div><blockquote>Is it <i>ready</i>?<br>Will</blockquote>"), "Yes.\nOn Monday Will wrote:\n> Is it ready?\n> Will");
    }

    #[test]
    fn copes_with_what_is_not_html() {
        assert_eq!(to_text("3 < 4 &amp; 5 &unknown; &#8364;5 &#x41; AT&T"), "3 < 4 & 5 &unknown; €5 A AT&T");
        assert_eq!(to_text("&lt;&gt;&quot;&apos;&lsquo;&rsquo;&ldquo;&rdquo;&ndash;&mdash;&hellip;&bull;&middot;"), "<>\"'‘’“”–—…•·");
        assert_eq!(to_text("&copy;&reg;&trade;&euro;&pound;&deg;&eacute;&egrave;&agrave;&ccedil;&ouml;&uuml;&auml;&szlig;&ntilde;"), "©®™€£°éèàçöüäßñ");
        assert_eq!(to_text("a&zwnj;&zwj;&shy;b"), "ab");
        assert_eq!(to_text("a<!-- <p>no</p> -->b<a title=\"x > y\" href='z'>c</a><style>never closed"), "abc");
        assert_eq!(to_text("Zażółć <"), "Zażółć <");
        assert_eq!(to_text("\u{200c} \u{200c}Sale"), "Sale");
    }
}
