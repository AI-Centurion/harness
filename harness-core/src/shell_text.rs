//! Splits the text of a shell command into the commands it chains.

/// The commands shell text `text` chains with `;`, `|`, `&` or line breaks outside quotes, trimmed, without empty ones.
/// A `&` next to a `>`, as in `2>&1`, only redirects output.
pub fn chained_commands(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let (mut quote, mut escaped, mut start) = (None, false, 0);
    let mut commands = vec![];
    for (i, &(at, c)) in chars.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        let next_to_redirect =
            i > 0 && chars[i - 1].1 == '>' || chars.get(i + 1).is_some_and(|n| n.1 == '>');
        match (c, quote) {
            ('\\', None | Some('"')) => escaped = true,
            (_, Some(q)) if c == q => quote = None,
            (_, Some(_)) => {}
            ('\'' | '"', None) => quote = Some(c),
            ('&', None) if next_to_redirect => {}
            (';' | '|' | '&' | '\n', None) => {
                commands.push(&text[start..at]);
                start = at + c.len_utf8();
            }
            _ => {}
        }
    }
    commands.push(&text[start..]);
    commands
        .into_iter()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect()
}

/// `text` without the bodies of its here-documents (`<<'END'` … `END`), which are input, not commands.
pub fn without_here_documents(text: &str) -> String {
    let mut kept = vec![];
    let mut end: Option<String> = None;
    for line in text.lines() {
        if let Some(word) = &end {
            if line.trim() == word {
                end = None;
            }
            continue;
        }
        kept.push(line);
        end = here_document_end(line);
    }
    kept.join("\n")
}

/// The word that ends the here-document `line` starts, if it starts one; `<<<` starts none.
fn here_document_end(line: &str) -> Option<String> {
    let (_, after) = line
        .split_once("<<")
        .filter(|(_, after)| !after.starts_with('<'))?;
    let word = after
        .trim_start_matches('-')
        .trim_start()
        .trim_start_matches(['\'', '"', '\\']);
    let word: String = word
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!word.is_empty()).then_some(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_split_at_separators_outside_quotes() {
        assert_eq!(
            chained_commands("cd a && cargo test 2>&1 | tail -3; ls &\npwd"),
            ["cd a", "cargo test 2>&1", "tail -3", "ls", "pwd"]
        );
        assert_eq!(
            chained_commands("echo 'a | b; é' \"c \\\" && d\" x\\;y"),
            ["echo 'a | b; é' \"c \\\" && d\" x\\;y"]
        );
        assert!(chained_commands(" ;\n").is_empty());
    }

    #[test]
    fn the_body_of_a_here_document_is_left_out() {
        assert_eq!(
            without_here_documents("cat > a <<'E'\ncargo test\nE\nnpm test"),
            "cat > a <<'E'\nnpm test"
        );
        assert_eq!(
            without_here_documents("grep x <<< y\nnpm test"),
            "grep x <<< y\nnpm test"
        );
    }
}
