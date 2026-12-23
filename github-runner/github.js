import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// The run's access to GitHub, in the files `gh` and `git` read without being told where: claude's commands do not get
// variables such as GH_CONFIG_DIR. Each command reads the token again, so a newer one replaces it while claude runs.
export function saveToken(home, token) {
  const configFolder = join(home, ".config", "gh");
  mkdirSync(configFolder, { recursive: true });
  writeFileSync(join(configFolder, "config.yml"), 'version: "1"\n');
  writeFileSync(join(configFolder, "hosts.yml"), `github.com:\n    oauth_token: ${token}\n    git_protocol: https\n    user: x-access-token\n`, { mode: 0o600 });
}

export function setUpGit(home, author) {
  const set = (name, value) => execFileSync("git", ["config", "--file", join(home, ".gitconfig"), name, value]);
  set("credential.https://github.com.helper", "!gh auth git-credential");
  set("user.name", author.name);
  set("user.email", author.email);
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
