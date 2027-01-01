//! What makes git and gh in an agent's shell fail with an error, where they would wait for an answer nobody can type or
//! on a connection that went quiet.

use super::*;

/// No sign-in prompts, and an HTTPS transfer ends after 30 seconds in which nothing arrived. GitHub sends a few bytes
/// every 5 seconds while it prepares an answer, so a slow one is not cut off.
pub const NETWORK_LIMITS: [(&str, &str); 7] = [
    ("GH_PROMPT_DISABLED", "1"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_CONFIG_COUNT", "2"),
    ("GIT_CONFIG_KEY_0", "http.lowSpeedLimit"),
    ("GIT_CONFIG_VALUE_0", "1"),
    ("GIT_CONFIG_KEY_1", "http.lowSpeedTime"),
    ("GIT_CONFIG_VALUE_1", "30"),
];

/// No questions, 15 seconds to connect, and the connection ends once GitHub leaves 3 checks, 10 seconds apart, unanswered.
const SSH_LIMITS: &str = "-o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=10 -o ServerAliveCountMax=3";

/// The `GIT_SSH_COMMAND` for an agent in `folder`: the user's own ssh command, which may name a key, with the limits added.
/// None when that is a program other than ssh, which may not take them.
pub fn limited_ssh_command(folder: &Path) -> Option<String> {
    let own = std::env::var("GIT_SSH_COMMAND").ok().or_else(|| run("git", folder, &["config", "core.sshCommand"]).ok());
    add_ssh_limits(own.as_deref().unwrap_or_default())
}

fn add_ssh_limits(own: &str) -> Option<String> {
    let own = Some(own.trim()).filter(|c| !c.is_empty()).unwrap_or("ssh");
    let program = own.split_whitespace().next()?;
    (Path::new(program).file_name()? == "ssh").then(|| format!("{own} {SSH_LIMITS}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_added_to_the_users_own_ssh_command() {
        assert_eq!(add_ssh_limits(""), Some(format!("ssh {SSH_LIMITS}")));
        assert_eq!(add_ssh_limits("/usr/bin/ssh -i ~/.ssh/work\n"), Some(format!("/usr/bin/ssh -i ~/.ssh/work {SSH_LIMITS}")));
        assert_eq!(add_ssh_limits("plink -batch"), None);
    }
}
