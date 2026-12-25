<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="128" alt="The Harness logo: a white wheel on indigo">

# Harness

**Run a team of coding agents from one screen.**

Queue the work. Agents build it in parallel, each on its own branch. You merge what's ready, from your Mac or your phone.<br>
Runs on Claude and DeepSeek, with more models on the way.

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
Mac app that works with your own accounts.

![The Harness window: projects, pull requests and agents on the left, a pull request's diff in the middle, and the work queue and a team chat on the right](docs/screenshots/pull-request.png)

<sub>Every picture here shows made-up data.</sub>

## How it works

1. **Add a task** to a project's queue, in your own words.
2. **Harness writes the brief.** It reads your code first, and asks you when something is unclear.
3. **An agent builds it** in its own git working tree, so agents don't edit each other's files, and opens a pull request.
4. **A red dot tells you it's ready.** Harness works that out from the pull request's checks, reviews and conflicts, not from the
   agent saying "done".
5. **You merge.** Harness then deletes the branch and working tree and updates your local `main`.

## Your models, your accounts

Harness is not tied to one model. Agents run on **Claude** or **DeepSeek** today, and support for more is planned. Pick an
account for each project, or let Harness choose.

**Out of tokens? The work carries on.** Add as many accounts as you have. When a Claude account reaches 95% of its five-hour or
weekly limit, its projects move to the next account, in the same conversation, and move back once the first has room again. You can change
the percentage for each one.

<p align="center">
  <img src="docs/screenshots/account-switching.png" width="640" alt="The accounts in Settings: a main login, a second Claude account and a DeepSeek account, each Claude account with the percentage to switch at, and Switch accounts automatically turned on">
</p>

## Slack, next to the code it's about

<img src="docs/screenshots/slack.png" width="340" align="right" alt="A Slack thread open in Harness, with a reply box and a Bring in Claude button">

When someone mentions you or sends you a direct message, the thread opens as a tab in Harness. You can also pull in any thread by
reacting to it with an emoji you choose.

- **It finds the project.** Harness works out which of your projects the thread is about.
- **An agent helps you answer.** Press **Bring in Claude** and it reads the thread with that project's code at hand.
- **It can write like you.** Harness can learn your style from your messages in public channels.
- **You send every reply.** The agent can only draft. Nothing is posted until you press **Send to Slack**.

<br clear="right">

## Issues, only if you want them

You don't need an issue tracker: type a task into the queue and it starts. If your work already lives in one, bring it in.

- **GitHub issues:** label an issue `triage` and it appears in its project.
- **Jira:** connect your Jira Cloud site in Settings and choose which projects and issues to list. Until you do, Jira stays out of
  sight.

Press **Triage** on an issue to add it to the queue. Harness replaces a GitHub issue's description with the brief it writes, and
closes the issue when the task is complete. A Jira issue keeps its description and is marked done.

## Install

You need a Mac with Apple Silicon, macOS 13 or newer, and a GitHub account. Harness runs its agents through
[Claude Code](https://code.claude.com/docs/en/setup), whichever model they use, so you also need that installed and signed in.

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
| **Secrets kept out of chats** | An agent asks for a key by name. You paste it into Harness, and the agent gets only the path of a file. |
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
- **It uses your own plans and API keys.** Several agents at once reach a usage limit sooner than one.
- **Your data stays on your Mac**, apart from what goes to the services you use: GitHub, the models you choose, and Cloudflare, Slack
  or Jira if you connect them. Harness has no server of its own and collects no usage data.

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

[MIT](LICENSE). Harness is an independent project and is not made by Anthropic or DeepSeek. Their names are their own
trademarks.
