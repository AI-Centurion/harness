// The run's access to GitHub: the token the Mac sends, kept in a config folder `gh` and `git` read each time, so a
// newer one replaces it while claude runs.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function saveToken(configFolder, token) {
  mkdirSync(configFolder, { recursive: true });
  writeFileSync(join(configFolder, "config.yml"), 'version: "1"\n');
  writeFileSync(join(configFolder, "hosts.yml"), `github.com:\n    oauth_token: ${token}\n    git_protocol: https\n    user: x-access-token\n`, { mode: 0o600 });
}

export function githubEnvironment(configFolder, author) {
  return {
    GH_CONFIG_DIR: configFolder,
    GIT_CONFIG_COUNT: "1",
    GIT_CONFIG_KEY_0: "credential.https://github.com.helper",
    GIT_CONFIG_VALUE_0: "!gh auth git-credential",
    GIT_AUTHOR_NAME: author.name,
    GIT_AUTHOR_EMAIL: author.email,
    GIT_COMMITTER_NAME: author.name,
    GIT_COMMITTER_EMAIL: author.email,
  };
}

// Puts the checkout on the task's branch: the one pushed by an earlier run, or a new one from where it stands.
export function checkOut(branch) {
  const git = (...args) => execFileSync("git", args, { stdio: "ignore" });
  try {
    git("fetch", "origin", branch);
    git("checkout", "-B", branch, "FETCH_HEAD");
  } catch {
    git("checkout", "-B", branch);
  }
}
