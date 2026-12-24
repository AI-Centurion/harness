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
1. Set up the relay: Settings → Remote connection.
2. Under Tasks on GitHub in the same tab, choose a repository of one of your projects and press **Set up GitHub**. Your
   browser opens GitHub's page for a new App with everything filled in; create it there.
3. GitHub sends the browser back to Harness, which keeps the App's private key in the Keychain and opens the page that
   installs the App. Install it on the repository.
4. Harness saves the token of the account the repository's project is set to use to the repository's secrets, as
   `CLAUDE_CODE_OAUTH_TOKEN`. On Automatic it takes the first account that has a token. It asks before it replaces a
   token that is already there. When the project's account has none, paste one (`claude setup-token` makes it) and press
   **Save Claude token to GitHub**. To set up another repository on the App's account, install the App on it, choose it
   and press the same button.

Only accounts with a token from `claude setup-token` count: not API keys or DeepSeek accounts. The main login counts once
it has a token: create it during setup or in Settings → Accounts. It comes first on Automatic. Sessions on the Mac do not
use it.
Harness sets the other secret, `HARNESS_RUNNER_SECRET`, itself.

### By hand
For an App that already exists, or to create one yourself:
1. [Create a GitHub App](https://github.com/settings/apps/new): no webhook; repository permissions Contents and Pull
   requests (read and write), Actions and Checks (read). For an organisation's repository, create it in the
   organisation's settings.
2. Install the App on the repository.
3. On the App's page, generate a private key (a `.pem` file).
4. Under Tasks on GitHub, open **Enter an existing app** and enter the App ID and the key file.
5. Save the Claude token as in step 4 above.

## What the runner gets
- A token for the one repository, renewed while the task runs; never the App's private key.
- A connection that carries only its own task's files. It cannot do what a paired phone can.
- No secrets besides the Claude token, and none of the Mac's apps or files. A task that needs them stops and asks.
- Nothing Claude says goes into the Actions log, which anyone can read on a public repository.

## Limits
- Harness holds one App, and an App made with **Set up GitHub** is private: it installs only on the account that owns it.
  So tasks run on GitHub for the repositories of one person or one organisation, not both.
- Runs use the repository's Claude token. After you change the project's account, press **Save Claude token to GitHub**
  again.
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
