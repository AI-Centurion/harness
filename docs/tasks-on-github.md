# Tasks on GitHub

A task whose text says `Worker location: GitHub` runs its Claude on a GitHub Actions runner
(`.github/workflows/claude-worker.yml`, `github-runner/`). Harness watches it and talks to it through the Mac's
Cloudflare relay, so it looks like any other worker. For each new task the triager recommends GitHub or the Mac, and
Harness asks. When the triager is very sure the task can be done and checked on a runner and its pull request can merge
without review, Harness asks neither where it runs nor whether it merges by itself: it adds `Automerge: yes` and
`Worker location: GitHub` to the task's text, and a task with no other questions goes straight into the queue. A
`Worker location: Mac` or `Automerge: no` line already in the text always wins. Until a worker has started on a task,
the GitHub and Local Mac buttons on its page change that line.

Tasks from a pull request's Code quality menu, and those that resolve a pull request's conflicts, run on GitHub without
asking when it is set up for the repository, and on the Mac otherwise. A Code quality task starts from the pull
request's branch and opens a pull request of its own into it, which Harness merges once its checks pass.

## Setting up
1. Set up the relay: Settings → Remote work.
2. Give the main login a token: under **GitHub runners doing queue items** in the same tab, press **Create** beside Main
   login's token. Skip this when a Claude account you added has a token.
3. In the same card, choose a repository of one of your projects and press **Set up GitHub**. Your browser opens
   GitHub's page for a new App with everything filled in; create it there.
4. GitHub sends the browser back to Harness, which keeps the App's private key in the Keychain and opens the page that
   installs the App. Install it on the repository.

To use another repository, install the App on it too; Harness needs nothing else from you.

### The Claude account of a run
Just before each run, Harness saves a Claude token to the repository's secrets as `CLAUDE_CODE_OAUTH_TOKEN`. **Claude
token** in the card says whose: one account's, or on Automatic the first account below its switch threshold that has a
token, the main login first. A project can override it in its own settings, under Accounts. The runner's choice is apart
from the account the project's sessions on the Mac use.

Only tokens from `claude setup-token` count: not API keys or DeepSeek accounts. Sessions on the Mac do not use the main
login's token.

Harness does not replace a `CLAUDE_CODE_OAUTH_TOKEN` it did not save. Runs in such a repository use that token, and the
card lists the repository with a button that lets Harness replace the token from the next run on.

Harness sets the other secret, `HARNESS_RUNNER_SECRET`, itself.

### By hand
For an App that already exists, or to create one yourself:
1. [Create a GitHub App](https://github.com/settings/apps/new): no webhook; repository permissions Contents and Pull
   requests (read and write), Actions and Checks (read). For an organisation's repository, create it in the
   organisation's settings.
2. Install the App on the repository.
3. On the App's page, generate a private key (a `.pem` file).
4. Under GitHub runners doing queue items, press **Use existing** and enter the App ID and the key file.

## What the runner gets
- A token for the one repository, renewed while the task runs; never the App's private key.
- A connection that carries only its own task's files. It cannot do what a paired phone can.
- No secrets besides the Claude token, and none of the Mac's apps or files. A task that needs them stops and asks.
- Nothing Claude says goes into the Actions log, which anyone can read on a public repository.

## Limits
- Harness holds one App, and an App made with **Set up GitHub** is private: it installs only on the account that owns it.
  So tasks run on GitHub for the repositories of one person or one organisation, not both.
- A run keeps the token it started with. Another account counts from the next run on.
- The runner has none of the Mac's own plugins or skills. Only a task from the Code quality menu gets some: Harness's
  `/harness:deklonk` skill, the `clean-code` skill, and the tools `crapper`, `mutator` and `cargo llvm-cov`.
- Another repository runs tasks with its own copy of `claude-worker.yml`, `github-runner/`, `relay/loader/` and the
  `.github/actions/` folders the workflow uses. Harness does not update the copy. One without the workflow's
  `code_quality` input cannot start tasks from the Code quality menu: copy these files again.
- A task the triager finds cannot be completed on a runner (it needs a secret, a Mac app, or files only on the Mac) runs
  on the Mac, even if its text said GitHub. Harness does not ask where to run it, and its GitHub button is disabled;
  hovering over the button shows why. Triaging the task again decides this anew.
- A task on several pull requests, and tickets nested under another, run on the Mac.
- GitHub ends a job after six hours; Harness starts another that resumes the session.
