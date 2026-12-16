//! `harness-command`: the `harness` commands an agent runs and the Claude Code status line and hooks, without the
//! app's window, so it links no Tauri, WebKit or AppKit. The app bundles it next to `harness` (tauri.conf.json
//! `externalBin`), and usage.rs writes its path into Claude Code's settings.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

/// Runs the command `args` names; for `--help`, prints the help; for anything else, prints it as an error.
fn run(args: &[String]) -> i32 {
    if let Some(code) = harness_core::dispatch(args) {
        return code;
    }
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        print!("{}", harness_core::help(false));
        return 0;
    }
    eprint!("{}", harness_core::help(false));
    2
}

#[cfg(test)]
mod tests {
    use super::run;

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn help_exits_0_and_anything_else_no_command_takes_exits_2() {
        assert_eq!(run(&strings(&["--help"])), 0);
        assert_eq!(run(&strings(&["-h"])), 0);
        assert_eq!(run(&strings(&[])), 2);
        assert_eq!(run(&strings(&["bogus"])), 2);
    }

    #[test]
    fn a_command_runs_and_gives_its_exit_code() {
        assert_eq!(run(&strings(&["secret", "done"])), 2);
    }
}
