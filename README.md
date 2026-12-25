<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="128" alt="The Harness logo: a white wheel on indigo">

# Harness

**Run a team of Claude Code agents from one screen.**

Queue the work. Agents build it in parallel, each on its own branch. You merge what's ready, from your Mac or your phone.

[![Latest release](https://img.shields.io/github/v/release/AI-Centurion/harness?label=release&color=403cbf)](https://github.com/AI-Centurion/harness/releases/latest)
[![Checks](https://github.com/AI-Centurion/harness/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/AI-Centurion/harness/actions/workflows/check.yml)
[![MIT license](https://img.shields.io/github/license/AI-Centurion/harness?color=403cbf)](LICENSE)
![macOS 13 or newer, Apple Silicon](https://img.shields.io/badge/macOS_13%2B-Apple_Silicon-403cbf?logo=apple)

[**Download for Mac**](https://github.com/AI-Centurion/harness/releases/latest) ·
[Install](#install) ·
[Guide](docs/guide.md) ·
[Discussions](https://github.com/AI-Centurion/harness/discussions) ·
[Contributing](CONTRIBUTING.md)

<a href="docs/media/harness.mp4"><img src="docs/media/demo.webp" width="840" alt="A 24 second tour: Claude's logo turns into the Harness wheel, then the app, the ready-to-merge conditions, the phone view and a chart of merged pull requests per day"></a>

<sub><a href="docs/media/harness.mp4">Watch it with sound</a> (24 seconds)</sub>

</div>

## Why Harness

An agent can write in minutes what used to take an afternoon. Run several and the slow part is you: finding which terminal is
waiting, which pull request is ready, and what each one was for.

Harness puts every project, agent and pull request in one window and marks the ones that need you. It is a free, open source
Mac app that runs the Claude Code you already have, with your own account.

![The Harness window: projects, pull requests and agents on the left, a pull request's diff in the middle, and the work queue and a team chat on the right](docs/screenshots/pull-request.png)

<sub>Every picture here shows made-up data.</sub>

## How it works

1. **Add a task** to a project's queue, in your own words.
2. **Harness writes the brief.** It reads your code first, and asks you when something is unclear.
3. **An agent builds it** in its own git working tree, so agents don't edit each other's files, and opens a pull request.
4. **A red dot tells you it's ready.** Harness works that out from the pull request's checks, reviews and conflicts, not from the
   agent saying "done".
5. **You merge.** Harness then deletes the branch and working tree and updates your local `main`.

## Install

You need a Mac with Apple Silicon, macOS 13 or newer, a [Claude Code](https://code.claude.com/docs/en/setup) login and a GitHub
account.

1. Download the `.dmg` from the [latest release](https://github.com/AI-Centurion/harness/releases/latest), open it, and drag
   Harness to Applications.
2. Run this in Terminal. Harness is not signed with an Apple developer certificate, so macOS blocks it until you do:

   ```sh
   xattr -cr /Applications/Harness.app
   ```

3. Open Harness. It checks for Claude Code, `tmux`, `git` and the GitHub CLI, and helps you install and sign in to whatever is
   missing.

Then type a name under **New project**, add a repository, and press **New item** to queue your first task.

On an Intel Mac or Linux, [build it from source](CONTRIBUTING.md#build-from-source). Windows is not supported.

### Just want a look?

With Node.js installed, this opens the interface in your browser on made-up data. No agents run.

```sh
git clone https://github.com/AI-Centurion/harness.git
cd harness && npm install && npm run mock
```

## What you get

| | |
| --- | --- |
| **A queue for each project** | Set how many tasks run at once. The rest wait their turn. |
| **Pull requests in the app** | Read the diff, ask for changes, approve, update the branch, resolve conflicts and merge. |
| **Production mode** | One switch per project adds strict rules: 100% test coverage of the changed functions, mutation testing and a limit on complexity. |
| **Several Claude accounts** | When one reaches its usage limit, the work carries on with the next. |
| **Secrets kept out of chats** | An agent asks for a key by name. You paste it into Harness, and the agent gets only the path of a file. |
| **Issues and messages** | See GitHub issues, Jira issues and Slack channels beside the work they belong to. |
| **Chats with your team** | Invite people to a chat about a project, and ask Claude in it. |
| **Timers and overnight work** | Run a task on a schedule, or let idle projects get a clean-up pull request at 3 am. |
| **Agents on GitHub** | Move tasks to GitHub's runners [once you set it up](docs/tasks-on-github.md). |

[The guide](docs/guide.md) covers each part, and [this comparison](docs/comparison.md) shows what Harness adds to Claude Code.

## From your phone

Scan a QR code to get your projects, agents and pull requests on your phone. It tells you when an agent has a question or a pull
request is ready to merge.

<p align="center">
  <img src="docs/screenshots/phone-projects.png" width="270" alt="On a phone: a project with its pull requests and agents">
  <img src="docs/screenshots/phone-queue.png" width="270" alt="On a phone: the queue, with tasks in review and in progress">
  <img src="docs/screenshots/phone-pull-request.png" width="270" alt="On a phone: a pull request with its diff and a Merge button">
</p>

The phone reaches your Mac through a relay on your own free Cloudflare account. The traffic is encrypted end to end.

## Before you run it

- **Agents act without asking about every step.** They run in Claude Code's `auto` permission mode, on your Mac, as you.
- **Some small tasks can merge by themselves.** Write `Automerge: no` in a task to always merge it yourself.
- **It uses your Claude plan.** Several agents at once reach a usage limit sooner than one.
- **Your data stays on your Mac**, apart from what goes to the services you use: Claude, GitHub, and Cloudflare, Slack or Jira
  if you connect them. Harness has no server of its own and collects no usage data.

[What Harness changes on your Mac and on GitHub](docs/guide.md#what-it-changes-outside-the-app) lists the rest.

## Contributing

Harness is built with [Tauri 2](https://v2.tauri.app/), Rust and React, and much of it was built by agents running in Harness.

- Found a bug or want a feature? Press the plus button beside the version in the sidebar, or
  [open an issue](https://github.com/AI-Centurion/harness/issues/new/choose). Harness can also set up the repository so your own
  agents fix it.
- Want to write code? Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the
  [good first issues](https://github.com/AI-Centurion/harness/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).
- Found a security problem? [Report it privately](SECURITY.md).

If Harness saves you time, a star helps other people find it.

## License

[MIT](LICENSE). Harness is an independent project and is not made by Anthropic. Claude is a trademark of Anthropic.
