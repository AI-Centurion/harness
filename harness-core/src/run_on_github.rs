//! `harness-command run-on-github`: asks whether a GitHub workflow can run commands in this Mac's place. No workflow
//! takes any command yet, so the answer is always to run them here.

/// `harness-command run-on-github "<command>" ...`: says which of the commands to run on this Mac, which is all of
/// them; an error for no command, or for one that is more than one.
pub fn run_on_github(commands: &[String]) -> Result<String, String> {
    if commands.is_empty() {
        return Err(crate::usage("run-on-github"));
    }
    if let Some(command) = commands.iter().find(|c| c.trim().is_empty() || is_chained(c)) {
        return Err(format!(
            "Give each command on its own, in its own quotes, from the folder it runs in: \"{command}\" is not one command."
        ));
    }
    let list: String = commands.iter().map(|c| format!("\n  {c}")).collect();
    Ok(format!("No GitHub workflow accepts these commands. Run them on this Mac:{list}"))
}

/// Whether shell text `command` holds more than one command: a `;`, `|`, `&` or line break outside quotes. A `&` next
/// to a `>`, as in `2>&1`, only redirects output.
fn is_chained(command: &str) -> bool {
    let text: Vec<char> = command.trim().chars().collect();
    let mut quote = None;
    let mut escaped = false;
    for (i, &c) in text.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        let redirects = c == '&' && (i > 0 && text[i - 1] == '>' || text.get(i + 1) == Some(&'>'));
        match (c, quote) {
            ('\\', None | Some('"')) => escaped = true,
            (_, Some(q)) if c == q => quote = None,
            (_, Some(_)) => {}
            ('\'' | '"', None) => quote = Some(c),
            (';' | '|' | '&' | '\n', None) if !redirects => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(commands: &[&str]) -> Result<String, String> {
        run_on_github(&commands.iter().map(|c| c.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn every_command_is_to_be_run_on_this_mac() {
        let answer = "No GitHub workflow accepts these commands. Run them on this Mac:\n  cargo test\n  npm test";
        assert_eq!(ask(&["cargo test", "npm test"]).as_deref(), Ok(answer));
    }

    #[test]
    fn no_command_gives_the_usage() {
        assert_eq!(ask(&[]), Err(crate::usage("run-on-github")));
    }

    #[test]
    fn commands_chained_in_one_argument_are_refused() {
        for chained in ["cd app && npm test", "npm ci; npm test", "npm test | tail", "npm test &", "npm ci\nnpm test", " "] {
            assert!(ask(&["cargo test", chained]).unwrap_err().contains("is not one command"), "{chained}");
        }
    }

    #[test]
    fn quoted_separators_and_redirected_output_are_part_of_one_command() {
        for single in ["npx vitest -t 'a | b; c'", "cargo test \"x \\\" && y\"", "cargo test 2>&1", "cargo test &> log", "grep a\\;b f"] {
            assert!(ask(&[single]).is_ok(), "{single}");
        }
    }
}
