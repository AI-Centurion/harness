# Contributing to Harness

Bug reports, ideas and pull requests are welcome. By taking part you agree to the [code of conduct](CODE_OF_CONDUCT.md).

- **Report a bug or ask for a feature.** Press the plus button beside the version at the bottom of Harness's sidebar, or
  [open an issue](https://github.com/AI-Centurion/harness/issues/new/choose).
- **Ask a question.** Use [Discussions](https://github.com/AI-Centurion/harness/discussions).
- **Report a security problem.** Do it privately: see [SECURITY.md](SECURITY.md).
- **Find something to work on.** Look at the
  [good first issues](https://github.com/AI-Centurion/harness/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).

## See the interface without installing anything

You need only Node.js. This opens the interface in your browser on made-up data; no agent runs and nothing is changed.

```sh
git clone https://github.com/AI-Centurion/harness.git
cd harness
npm install
npm run mock
```

Add `?scenario=empty`, `offline` or `guest` to the address for other states.

## Making a change

1. Fork the repository and make a branch.
2. Make the change, with tests. Keep a pull request to one subject.
3. Run the checks for what you changed:

   | Part | Commands |
   | --- | --- |
   | Interface (`src/`) | `npx tsc --noEmit`, `npm run lint`, `npm test` |
   | Rust (`harness-core/`, `src-tauri/`, `harness-command/`) | `cargo test` |

4. Start the pull request's title with `feat:` for a feature or `fix:` for a repair. Titles choose the next version number.
5. Open the pull request against `main`. On your first one, a maintainer has to start the checks. The owner reviews every
   pull request from a fork before it merges.

## Build from source

Harness builds on macOS and Linux.

- **Rust** (stable) with `cargo`, from [rustup.rs](https://rustup.rs/). Add `~/.cargo/bin` to your
  `PATH` if `cargo` is not found.
- **Tauri CLI 2**: `cargo install tauri-cli --version "^2" --locked`
- **Node.js** 20 or newer, with `npm`.
- **macOS**: Xcode Command Line Tools (`xcode-select --install`). Linux needs the packages in
  [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).
- `tmux`, `claude`, `git` and `gh` (signed in) on the app's `PATH`.

```sh
npm install
cargo tauri dev
```

The first build takes several minutes. To keep a development build running in the background
instead, run `./start.sh`; `./start.sh stop` stops it. It starts `cargo tauri dev` again whenever
the app quits, and rebuilds after a build that failed once a file in `src-tauri` changes. Only one
copy runs at a time, and its output goes to `$TMPDIR/harness-dev.log`. For a release bundle run `cargo tauri build` (output in
`target/release/bundle/`). A development build never updates itself. On a Mac it starts minimized to
the Dock without taking the focus; set `HARNESS_DEV_WINDOW_OPEN=1` to open its window normally. It
keeps its data in `dev.harness.desktop.dev` and its tmux sessions under `harness-dev-`, separate from
the installed app.

## Where things are in the code

```
src/App.tsx                 All UI
src/styles.css              All styling
src-tauri/src/main.rs       Tauri commands
src-tauri/src/workspace.rs  Project folders
src-tauri/src/terminal.rs   Terminals attached to tmux
src-tauri/src/shell_path.rs The login shell's PATH for an app opened from Finder
src-tauri/src/files.rs      A session's Markdown and CLAUDE.md files
harness-core/src/lib.rs     The `harness` commands and Claude Code hooks, shared with harness-command
harness-core/src/db.rs      Database and schema migrations
harness-core/src/sessions.rs Running Claude Code sessions, agents and transcripts
harness-core/src/tmux.rs    Starting Claude Code in tmux, typing into a pane
harness-core/src/git.rs     Branches, working trees and pull requests
harness-command/src/main.rs The `harness` commands and hooks without the app's window
src-tauri/tauri.conf.json   App name, identifier, window size
```

## Reporting a bug or asking for a feature in the app, and fixing it

The plus button after the version at the bottom of the sidebar ("Feature or bug") starts a
conversation in the System project with the issue reporter, told the running Harness version and
given a fresh copy of this repository's source. It opens with a warning that everything in the
conversation is published on GitHub, so nothing sensitive should be pasted. It then asks whether
you are reporting a bug or asking for a feature, and next asks one open question: describe the
feature you want, or what happened, adding screenshots if you like. Only after that answer does it
read the source and ask follow-up questions, only those your answer left open: for a feature, what
it does and what it is worth; for a bug, what you expected, the steps that make it happen, how
often, and what you do about it now. It names the code that probably causes a bug, and the bug's
issue also holds the Harness version. Once you confirm the draft, it files the issue here with the
`triage` label and `bug` or `feature-request`.

Every screenshot pasted into the conversation is attached to the issue. `file_issue` accepts only
images pasted in Harness (the app's `attachments` folder) or into Claude Code (its
`/tmp/claude-<uid>/…/images/` folder), so no other file on the Mac can be published. It forks this
repository on the account `gh` is signed in as (or reuses the fork), commits the images to the
fork's `issue-images` branch, which shares no history with `main`, and pushes it with `gh`'s
credentials; the issue shows each image by its raw URL on that branch. The images are public on
your fork. If the push fails, no issue is filed. `gh issue create --attach` is not used, as it
needs write access to this repository.

After filing, the issue reporter asks whether you want to fix it yourself. If you do, `fix_issue`
forks this repository on the account `gh` is signed in as (or reuses the fork) and brings the
fork's `main` up to this repository's `main` through GitHub's API, which also mends a fork whose
`main` is missing or shares no history. It then looks for a project with a clone of the fork among
its project contexts; when there is none, it makes a project named Harness and clones the fork into
it. Last, it adds the issue, with its title, link and body, to that project's queue as an ordinary
task: it is triaged like any other, then a worker builds it on a branch of the fork and opens a
pull request from the fork into this repository's `main`.

Repository settings this flow relies on, set by hand: under Settings → Actions → General, keep
**Require approval for first-time contributors** (or the stricter "for all outside collaborators")
on, so a first-time contributor's pull request runs no workflow until a maintainer approves it.
Pull requests from forks get no secrets, `.github/CODEOWNERS` asks the owner to review every
change, and the release and mutation workflows run only in this repository.

## Releasing

Every push to `main` publishes a release. GitHub Actions picks the next version from the commit
titles since the latest tag (a `feat` gives a minor bump, anything else a patch; a breaking change
gives a minor bump below 1.0.0 and stops the run at 1.0.0 or above), builds
`Harness_<version>_aarch64.dmg` (Apple Silicon only), tags the commit and attaches the `.dmg` to a
new release on this repository's [Releases page](https://github.com/AI-Centurion/harness/releases).

The release is built and signed on Linux, so it needs no Mac runner. What only a Mac can make (the compiled Swift code,
and the names the app uses from Apple's libraries) is committed in
[`src-tauri/mac-built/`](src-tauri/mac-built/README.md). A pull request that changes Mac-only code, dependencies or the
build itself ([`changes-mac-build.sh`](scripts/mac-release/changes-mac-build.sh)) runs the same Linux build, which shows
when it has to be remade; so does every push to `main`.

To publish a chosen version by hand, for example 1.0.0, from an up-to-date `main`:

```sh
git tag v1.0.0 && git push origin v1.0.0
```
