# Tasks on GitHub

A task whose text says `Worker location: GitHub` runs its Claude on a GitHub Actions runner
(`.github/workflows/claude-worker-shared.yml`, `github-runner/`). Harness watches it and talks to it through the Mac's
Cloudflare relay, so it looks like any other worker. For each new task the triager recommends GitHub or the Mac, and
Harness asks only when the triager names a specific doubt about it. Each answer is settled on its own: when the
triager names no doubt about where the task runs, or about whether its pull request merges by itself, Harness adds its
`Worker location: GitHub` or `Mac` line, or its `Automerge: yes` or `no` line, to the task's text instead of asking (the triager answers `no` for a significant
interface change, so you can try it first, and `yes` for a small interface fix),
and a task with no other questions goes straight into the queue. A `Worker location:` or
`Automerge:` line already in the text always wins, and a task whose pull requests always wait for review is never given
`Automerge: yes`. Until a worker has started on a task,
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

### Another repository
Install the App on it too, then add this file to its default branch as `.github/workflows/claude-worker.yml`:

```yaml
name: Claude worker
run-name: Claude worker ${{ fromJSON(inputs.options).run_id }}

# Runs a task's Claude for the Harness app. docs/tasks-on-github.md in AI-Centurion/harness holds this file for other
# repositories to copy.
on:
  workflow_dispatch:
    inputs:
      options:
        description: What the Harness app tells the run, as JSON
        required: true
        type: string

permissions:
  contents: read

jobs:
  claude:
    name: Claude worker
    uses: AI-Centurion/harness/.github/workflows/claude-worker-shared.yml@main
    with:
      options: ${{ inputs.options }}
    secrets:
      CLAUDE_CODE_OAUTH_TOKEN: ${{ secrets.CLAUDE_CODE_OAUTH_TOKEN }}
      HARNESS_RUNNER_SECRET: ${{ secrets.HARNESS_RUNNER_SECRET }}
```

It calls `claude-worker-shared.yml` on Harness's `main`, which does all the work, so this file stays the same when Harness
gets new options. Before each run Harness reads it on GitHub, and starts nothing when it does not accept what Harness
sends. The run uses two repository secrets, `CLAUDE_CODE_OAUTH_TOKEN` and `HARNESS_RUNNER_SECRET`. Harness saves both
itself.

When the repository's checks need more than GitHub's `ubuntu-24.04` runner has, add its own preparation as
`.github/actions/claude-worker-setup/action.yml`. The shared workflow runs that file, if it exists, after checking out the
repository and installing Node, and before installing Claude Code. Such a file cannot declare `services`, so start a
database in a step. It hands environment variables to the worker through `$GITHUB_ENV`. For example, for Postgres and Go:

```yaml
name: Claude worker setup
description: Prepares a runner for this repository's checks.
runs:
  using: composite
  steps:
    - name: Start Postgres
      shell: bash
      run: |
        docker run -d --name postgres -p 5432:5432 -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=app_test postgres:17
        timeout 60 sh -c 'until docker exec postgres pg_isready -h localhost -U postgres; do sleep 1; done'
        echo "TEST_DATABASE_URL=postgres://postgres@localhost:5432/app_test" >> "$GITHUB_ENV"
    - uses: actions/setup-go@v7
      with:
        go-version-file: go.mod
    - shell: bash
      run: go mod download
```

Harness's own file also installs Playwright's Chromium, so a worker can run `npm run e2e`, and
`npm run e2e:update`, whose changed screenshots it commits and pushes itself. The shared workflow and `e2e.yml` both run
on `ubuntu-24.04`, because the screenshots show that version's fonts: change the two together.

### The Claude account of a run
Just before each run, Harness saves a Claude token to the repository's secrets as `CLAUDE_CODE_OAUTH_TOKEN`. **Claude
token** in the card says whose: one account's, or on Automatic the first account below its switch threshold that has a
token, the main login first. A project can override it in its own settings, under Accounts. The runner's choice is apart
from the account the project's sessions on the Mac use.

Only tokens from `claude setup-token` count: not API keys or DeepSeek accounts. Sessions on the Mac do not use the main
login's token.

Harness does not replace a `CLAUDE_CODE_OAUTH_TOKEN` it did not save. Runs in such a repository use that token, and the
card lists the repository with a button that lets Harness replace the token from the next run on.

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
- A connection that carries only its own task's files and its servers' pages. It cannot do what a paired phone can, nor
  open a connection to the Mac or the phone. The Mac opens connections only to the servers the runner has listed.
- Its [servers](guide.md#what-it-does) in the project's list, to open from the Mac or a phone. Their commands run apart
  from Claude's login and the task's GitHub token.
- When its network allows no direct connection to the Mac, Harness starts another runner before any work, up to twice,
  then uses the relay.
- No secrets besides the Claude token, and none of the Mac's apps or files. A task that needs them stops and asks.
- Nothing Claude says goes into the Actions log, which anyone can read on a public repository, nor do network
  addresses, keys or the contents of a server's pages. Keep servers with customer data in a private repository.
- With Trim prompts on, the Linux `harness-command` from Harness's latest release, checked against the attestation
  its release build made. It runs the prompt-trimming proxy in front of Claude, as on the Mac, and the copies of the
  first request before and after trimming go back to the Mac through the encrypted connection, never into the log or
  an artifact. If the runner cannot fetch or start it, Claude goes straight to the API and the agent's errors say why.

## Limits
- Harness holds one App, and an App made with **Set up GitHub** is private: it installs only on the account that owns it.
  So tasks run on GitHub for the repositories of one person or one organisation, not both.
- A run keeps the token it started with. Another account counts from the next run on.
- The runner has none of the Mac's own plugins or skills. Every task gets Harness's `/harness:deklonk` skill, the
  `clean-code` skill, and the tools `crapper`, `mutator` and `cargo llvm-cov`.
- `harness-command run-on-github` starts no workflow there: it tells the worker to run the commands itself, on its
  runner.
- Every repository runs the shared workflow and runner program on Harness's `main`, which may be newer than the installed
  app.
- A task the triager finds cannot be completed on a runner (it needs a secret, a Mac app, or files only on the Mac) runs
  on the Mac, even if its text said GitHub. Harness does not ask where to run it, and its GitHub button is disabled;
  hovering over the button shows why. Triaging the task again decides this anew.
- A task on several pull requests, and tickets nested under another, run on the Mac.
- GitHub ends a job after six hours; Harness starts another that resumes the session. Its servers
  are listed as stopped until Claude starts them again there.

## Docker images
Agents build and test a repository's Docker images on a GitHub runner, so the Mac needs no Docker:

```
harness-command run-on-github "docker build -f Dockerfile.worker ."
```

Harness sends the agent the result, with the end of the log when the build or the test fails. The image stays on the
runner: nothing is pushed, and the workflow needs no secrets.

Add this file to the repository as `.github/workflows/docker-build.yml`, with its own builds under `options` and a test for
each under `test`:

```yaml
name: Docker build
run-name: ${{ inputs.command }}

# Builds and tests one of this repository's Docker images. `harness-command run-on-github` finds the command among the
# options below. docs/tasks-on-github.md in AI-Centurion/harness holds this file for other repositories to copy.
on:
  workflow_dispatch:
    inputs:
      command:
        description: The build to run
        required: true
        type: choice
        options:
          - docker build .
          - docker build -f Dockerfile.worker .

permissions:
  contents: read

jobs:
  docker:
    name: Docker
    uses: AI-Centurion/harness/.github/workflows/docker-build-shared.yml@main
    with:
      command: ${{ inputs.command }}
      # The built image's name is in $IMAGE. A build that is not named here is not tested.
      test: >-
        ${{ inputs.command == 'docker build .' && 'docker run --rm "$IMAGE" --version'
        || inputs.command == 'docker build -f Dockerfile.worker .' && 'docker run --rm "$IMAGE" worker --help'
        || '' }}
```

- GitHub can start the workflow only once the file is on the default branch. After that, a build added to `options` on a
  branch can run on that branch.
- The command given to `run-on-github` must be the same as the option, word for word. GitHub refuses any other.
- Each option is one `docker build`, run from the repository's root. `--push`, `--output` and `--cache-to` are refused, and
  so are shell characters such as `&&` and `$`.
- When all builds have the same test, write it as plain text: `test: docker run --rm "$IMAGE" --version`.
- Each command has its own layer cache in the repository's GitHub Actions cache. A branch reads its own cache and the
  default branch's.
