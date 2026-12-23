# Tasks on GitHub

A task whose text says `Worker location: GitHub` runs its Claude on a GitHub Actions runner
(`.github/workflows/claude-worker.yml`, `github-runner/`). Harness watches it and talks to it through the Mac's
Cloudflare relay, so it looks like any other worker. For each new task the triager recommends GitHub or the Mac, and
Harness asks. Until a worker has started on a task, the Worker location menu on its page changes that line.

## Setting up
1. Set up the relay: Settings → Remote connection.
2. [Create a GitHub App](https://github.com/settings/apps/new): no webhook; repository permissions Contents and Pull
   requests (read and write), Actions and Checks (read).
3. Install the App on the repository.
4. On the App's page, generate a private key (a `.pem` file).
5. Enter the App ID and the key file under Settings → Remote connection → Tasks on GitHub.
6. Add a Claude token to the repository's secrets as `CLAUDE_CODE_OAUTH_TOKEN` (`claude setup-token` makes one).
   Harness sets the other secret, `HARNESS_RUNNER_SECRET`, itself.

## What the runner gets
- A token for the one repository, renewed while the task runs; never the App's private key.
- A connection that carries only its own task's files. It cannot do what a paired phone can.
- No secrets besides the Claude token, and none of the Mac's apps or files. A task that needs them stops and asks.
- Nothing Claude says goes into the Actions log, which anyone can read on a public repository.

## Limits
- Runs use the repository's Claude token, not the account chosen for the project.
- The runner has none of the Mac's plugins or skills.
- A task on several pull requests, and tickets nested under another, run on the Mac.
- GitHub ends a job after six hours; Harness starts another that resumes the session.
