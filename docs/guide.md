# Harness guide

What each part of Harness does, what it changes on your Mac and on GitHub, and where it keeps its data. To install it, see the
[README](../README.md).

- [What it does](#what-it-does)
- [What it changes outside the app](#what-it-changes-outside-the-app)
- [Updates](#updates)
- [Where the data lives](#where-the-data-lives)
- [Known limits](#known-limits)
- [Keyboard use](#keyboard-use)

## What it does

**Sidebar**
- Create, rename (F2 or double-click), archive and unarchive projects.
- Each project's ☰ menu: Add project context… (a folder), Add repository… (clone from GitHub), Project settings…, Archive.
- A project with nothing in it shows an "Add a repository or local folder…" button in the main area.
- Switches in the same menu, per project: "Show recently closed agents" and Prototype / Production.
- Project settings… → Pull requests: per repository, Relevant (the default: the pull requests you
  opened, reviewed, were asked to review or commented on, and those whose branch is checked out in a working tree on
  this computer, with "Show all" for the rest), None, or All. Harness agents open pull requests under your login, so a
  pull request an agent opened counts as yours only in the project whose agent opened it; in other projects it is
  relevant only if you reviewed it, were asked to review it, commented on it, or have its branch checked out here. The
  ready-to-merge count beside the project's name counts only relevant ones, and none from a repository set to None.
- Production (💪 on the project) adds rules to the project's sessions: terse pull request descriptions
  and screenshots of interface changes, before and after. Workers publish the pictures with
  `harness-command publish-images`, on a branch `pr-images` of the pull request's repository. Harness does not merge a
  pull request by itself while it changes interface files and its description has neither a picture nor one of two
  reasons: `No screenshots: nothing on screen changed.`, or `No screenshots: the attempt failed.` with a `Command:` and
  an `Error:` line. The pull request's page and a camera in the list say so, its worker is told once, and GitHub's
  auto-merge is off meanwhile. Editing the description ends the hold, and pressing Merge merges at once.
  `harness-command coverage` writes a Coverage section into the description of the branch's pull request: a table
  `File | Before | After | Change` of the files it changed, measured on the branch and on the commit it starts from.
  It runs the coverage commands the project's CLAUDE.md names, `cargo llvm-cov --workspace` in a Cargo project and
  `npm run coverage` where package.json has a `coverage` script, each only when its kind of file changed: on GitHub
  where a workflow of the repository accepts the command, as `harness-command run-on-github` does, and otherwise on
  this computer, in a temporary working tree for the starting commit. It replaces the section when there is one,
  adds it after the rest otherwise, and leaves the rest of the description alone. It installs no tool: when none
  works, the section says coverage was not measured and why. Workers on GitHub runners have it too.
  The triager ends each brief with a step to run `/harness:deklonk` on the files the work changed (left out when the item is itself a `/harness:deklonk` run or a clean-up). Once the work
  itself is done, the worker runs the skill in the same pull request, adds its "Before and after" table to the
  description and then marks the pull request ready for review. The
  judge, which decides whether a pull request could merge without you, says no unless that table is there
  with every function at 100% coverage and a CRAP score under 10.
  In a pull request, the skill runs mutation testing on, and refactors, only the lines the pull request changed.
  It does not check the unchanged lines of a changed function; the overnight clean-up works on whole functions.
  The skill ships with Harness as the `harness` plugin, which every session Harness starts loads; a
  `deklonk` skill of your own in `~/.claude/skills` is turned off in those sessions, and left as it is. The
  skill needs two command-line tools, `crapper` and `mutator`, and asks before installing them.
  In a repository with a `.github/workflows/deklonk.yml`, as Harness's own has, the skill runs on a GitHub runner
  instead and pushes its commits to the branch; the worker waits for it. This goes for a Production worker's last
  step, Run all in the Code quality menu and the overnight clean-up. In every other repository it runs on this Mac.
  When [tasks on GitHub](tasks-on-github.md) are set up, every task of the Code quality menu runs on a GitHub
  runner as a whole, Run all included, and starts no second run.
  The workflow starts Claude with the Actions secret `CLAUDE_CODE_OAUTH_TOKEN`, a token from `claude setup-token`.
- Timers start a run of Claude each time a cron string matches: on this Mac as a conversation in the project, or on
  GitHub in one of the project's repositories, also while the Mac is off. The findings of a timer on GitHub are issues
  there; its row counts its runs and open findings. [Timers on GitHub](tasks-on-github.md#timers-on-github) covers setup,
  secrets and limits.
- Selecting a project opens its queue. The panel under the project lists its workers, pull requests,
  project context, files, branches and working trees.

- Cmd+Shift+F (Ctrl+Shift+F elsewhere than a Mac) opens the new queue item dialog for the Harness project from anywhere, without leaving the page you are on. It does nothing unless the app has a project whose context folder is named `harness`.
- Cmd+Shift+C (Mac only) opens the Collaborate chat, or closes it when it is open. It does nothing while Collaborate is not shown.

**Settings** (Cmd+, or Ctrl+, from anywhere, or the button at the bottom of the sidebar)
- The info icon beside a setting explains it. Each change is saved as you make it; text is saved when you pause typing. A persona you edit has its own Save.
- Rules for agents: instructions given to every queue worker and conversation the app starts.
  When an update changes the default, Harness merges it into your rules at start: new rules come in, rules you added
  or removed stay so, and where you and the new default changed the same rule, yours is kept. The sidebar then shows
  "Rules for agents updated" until you click it; the click opens this section, which lists the rules that came in and
  yours that were kept beside the default's version, with "Restore previous rules" to put back what you had. Rules
  that equal an earlier default are replaced without a notice; rules that resemble no default, written from scratch,
  are left as they are. Agents already running keep the rules they started with.
- Notifications: a switch, on by default, for the Mac's own notifications when a worker or conversation asks a question or a pull request is ready to merge. Phones get theirs either way.
- Show keyboard shortcuts on buttons: a switch, on by default, that shows Cmd+N on New item and Cmd+Shift+N on New chat (Ctrl+N and Ctrl+Shift+N elsewhere than a Mac). The phone layout never shows them.
- Limits: how many agents run in parallel and how many working trees they share, each next to the number this Mac's memory or free disk space allows for.
- Remote work: sets up the relay your phone and the people you invite connect through. Harness signs in to Cloudflare in your browser and deploys the relay, and the address your phone opens servers at, to your own free Cloudflare account. It asks for the Workers Admin permission, as Cloudflare lets no lesser one create them. They serve only your Mac. If an update of the relay fails, Harness tries again by itself. The switch that shares Harness with the people you invite is here too.
- GitHub runners, under Remote work: the GitHub App that lets queue items run on GitHub, and the Claude account whose token those runs use. On Automatic, Harness picks the first account below its usage limit before each run ([setting it up](tasks-on-github.md)).
- Multiple Claude accounts: add another Claude account by pasting a token from `claude setup-token`, or remove
  one. Adding and removing work only in the window on the Mac. The main login can have a token too, created during
  setup or under Remote work, for tasks that run on GitHub: Harness runs `claude setup-token` out of sight and saves
  the token once you approve access in the browser. Sessions on the Mac keep its full login.
- Project settings…: instructions for one project's agents, and "Move to CLAUDE.md", which adds a
  task to the queue that moves them into the repository's `CLAUDE.md` through a pull request. Also the
  project's Claude account: Main login, an added account, or Automatic, which starts each new worker
  on the first account (Main login first, then the order in Settings) that has not reached its usage limit.
  A project fixed to an added account shows that account's name under the project's name. A second
  choice sets the account for the project's runs on GitHub; it follows the app's setting until you change it.

![The settings of the project Harness, with its Claude account set to Automatic on this Mac and on GitHub runners](screenshots/accounts.png)

**Secrets**
- When an agent needs a key, token or password, it asks Harness for it by name and says why, instead of asking you
  to paste it into the chat. Every worker and conversation Harness starts gets this rule, and is told to put it in the
  brief of any agent that may need a key.
- Harness shows a paste box with the name and the reason, on the Mac and on a paired phone. What you paste is saved to
  a file on the Mac that only your user can read, and the agent gets only the file's path. The key does not appear in
  the chat, the terminal or Claude's history.
- The file is deleted when the agent says it is done with it, or after 10 minutes, and any file left over is deleted
  when Harness starts.

![The paste box over the Harness window: an agent asks for cpln-prod-token to create the Control Plane secret for the billing service, with a password field and Save and Cancel buttons](screenshots/secret.png)

**Slack** (Settings → Slack, and the Slack tabs in Collaborate)
- Signed in with "Process new mentions" on, a mention of you or your user groups, or a direct message from a person or
  app, opens a Slack tab in Collaborate.
- Mute sender: the button at the top of a Slack tab, such as "Mute Google Calendar", stops that sender's messages
  from opening tabs, and ends the tab. In a direct message it mutes the app or person it is with; elsewhere, the
  person who called on you. A message you react to with Harness's emoji still opens a tab, and a muted sender's
  messages still show in a tab that is open for another reason.
- Settings → Slack lists the muted senders of the signed-in workspace, each with an Unmute button.

**Messaging** (WhatsApp, Google Messages, Instagram, Telegram, Discord, Gmail and Microsoft Teams tabs in Collaborate, for the users it is switched on for)
- A new message from a person opens a tab for the conversation. Only your Send button, or Enter, sends a reply.
- In a Google Messages (text) chat, the paperclip at the left of Send attaches photos and files, several at a time and of
  any type; pasting a photo into the reply box, or dropping files on it, attaches them too. Send works with no text.
- Each photo and file goes as a message of its own, one at a time, then the text. Once one is sent it leaves the reply
  box; if one fails, sending stops and the rest and the text stay with the error, so Send again sends nothing twice.
- Files over 100 MiB say "Not added: too large to send in a text chat" and are left out. A carrier may refuse a smaller
  file in a chat that goes as MMS; the message in the chat then says "Not sent: the file is too large for this
  conversation".
- WhatsApp, Instagram, Telegram and Discord chats send text only.
- Microsoft Teams: check it on the Connections page, then Sign in with Microsoft on its page, in the browser. Only work
  and school accounts work; Microsoft does not let apps read a personal account's Teams chats. Some organizations let
  only their administrator approve apps: the page then says so, and once it is approved, sign in again.
- Teams one-to-one and group chats come in every 20 seconds, with names, pasted pictures, shared files, edits and
  deletions; meeting and channel chats do not. Reading a chat marks it read in Teams. Replies send text only.
- Mute in a Teams chat mutes it in Harness only: Microsoft does not share the chats muted in Teams. Disconnect deletes
  Harness's copy of the chats; Teams keeps them.

**Telegram** (Settings → Connections, then Settings → Telegram; for the users messaging is on for)
- Harness signs in to your own Telegram account, not a bot. Telegram asks every program for an API ID and API hash:
  sign in at my.telegram.org, open API development tools, fill in the form, and copy App api_id and App api_hash into
  the Telegram page. Harness keeps the hash in the Keychain; backups leave it out.
- Sign in to Telegram shows a QR code: on the phone, Telegram → Settings → Devices → Link Desktop Device. An account with
  a two-step password asks for it next; a wrong one can be typed again.
- A new message in a direct chat or a group opens a tab in Collaborate, with the chat's older messages, names, photos
  and files. Channels open no tabs. A chat muted in Telegram opens no tab either.
- Harness marks a chat read in Telegram once you read it in its tab. Claude reads a chat only once you press Bring in
  Claude.
- Disconnect signs Harness out of the account and deletes Harness's copy of its chats.

**Discord** (Settings → Connections, then Settings → Discord; for the users messaging is on for)
- Harness signs in to your own Discord account, not a bot. Discord does not allow other programs on a personal account,
  so it may lock or close the account; the page says so above Sign in to Discord.
- Sign in to Discord opens Discord's own page in a window that keeps nothing once closed. Two-factor and captcha steps
  work there as usual; once Discord shows your chats, the window closes and Harness keeps the sign-in on this Mac.
- A new direct or group message opens a tab in Collaborate, with older messages, names, photos and files. In a server,
  only a message that mentions you or one of your roles opens a tab; @everyone and @here do not. Conversations and
  servers muted in Discord open no tabs.
- Harness marks a conversation read in Discord once you read it in its tab, and sends no typing signals. Claude reads a
  conversation only once you press Bring in Claude.
- When Discord ends the sign-in, the page says so; sign in again to go on.
- Disconnect signs Harness out of the account and deletes Harness's copy of its chats and files.

**Jira and GitHub comments** (the comment tabs in Collaborate)
- Every 2 minutes Harness looks for new comments on the Jira tickets, GitHub issues and pull requests that involve you
  (you opened it, it is assigned to you, you review it, commented on it or are mentioned in it), in the repositories
  and Jira projects connected to your projects. Each one with a new comment from a person opens a tab in Collaborate,
  with a dot while it has comments you have not seen. Bots' comments are left out.
- The first look only notes the time, so older comments open no tabs. Your own comments never mark a tab unread.
- The box under the comments posts a reply under your own account: on Jira through your Jira sign-in, on GitHub
  through the `gh` signed in on this Mac, never the Harness GitHub App.
- End closes the tab until someone else comments again. Comment tabs show only to you, not to invited people.

**Phone** ("Pair phone" at the bottom of the sidebar, once the relay is set up in Settings → Remote work)
- Shows a QR code that pairs one phone, with full access. The relay passes on encrypted frames only.
  A phone with full access gets the same projects, terminals, agents and pull requests, with a row of keys under the terminal.
- Notifications: on the phone, open Settings in Harness and switch on Notifications; on an iPhone, first add Harness
  to the Home Screen (Share, then Add to Home Screen) and open it from there. The Pair phone dialog on the Mac lists the
  paired devices and the phones getting notifications, with a Remove button for each.

<p>
  <img src="screenshots/phone-projects.png" width="300" alt="Harness on a phone: the project list open, with one project's pull requests and agents">
</p>

**Servers** (the servers icon on a project's row)
- Lists the servers the project's agents started for you to look at, on this Mac and on GitHub runners, each with a
  button to open it and one to stop it. An agent starts one with `harness-command server --user-facing`, the same way
  in both places.
- On the Mac, a server on a GitHub runner opens at an address of its own, `http://<server>.localhost:<port>`. Harness
  listens on that port for this Mac only and carries the page over the runner's encrypted connection: straight to the
  runner when the networks allow it, else through your relay, which cannot read it. Live reload, WebSockets, uploads
  and large files work.
- On a phone, a tap on any listed server opens it, one on the Mac included. The page opens at a second address on your
  Cloudflare account, which Harness sets up together with the relay, and comes encrypted from the Mac to the phone.
  Only a phone paired with full access can open servers, not one with read access nor a person you invited.
- One server is open on a phone at a time. All of them share that one address, so the phone's browser does not keep them
  apart as the Mac's does: opening another closes the first and clears what it saved in the browser. The page gets
  access to its own server only, never to Harness.
- Sign-in: a login service that accepts only a callback to plain `http://localhost:<port>` refuses a server on a
  runner. Register the server's own address, as the browser shows it, with that service. On a phone, a sign-in that
  leaves the page for another site and comes back does not work.
- On a phone, a server's page cannot open a WebSocket from a web worker or have a service worker of its own, and does
  not reach the server's other ports. What goes through the relay counts towards the 1 GB a day a phone may use.
- A server on a runner ends with the runner, after six hours at the latest. The list then shows it as stopped until the
  task's Claude starts it again on the next runner.
- Keep servers that show customer data in a private repository: anyone can read the job logs of a public one. Harness
  writes no addresses, keys or page contents to the log, but what a build or test of yours prints is up to you.

**Follow me** (in the shared chat)
- Click "Follow me" in a chat and everyone else who has that chat open sees what you are looking at: your project, item,
  tab, menus, dialogs and scrolling, as you change them. Anyone in the chat can do it, also people you invited. One
  person presents at a time; when someone else clicks "Follow me", they take over.
- A bar across the top names who presents and who follows. "Stop presenting" ends it for everyone, and so does closing
  Harness or losing the connection. Each window then stays on the page it was on.
- "Stop following" gives you your own window back; "Rejoin" follows again while the person still presents. Someone who
  opens the chat later gets a "Follow" button.
- You see each other's cursors with their names, on the same thing in every window, whatever its size.
- While you follow, the page is read-only: a drag draws a line in your color on everyone's screen and a click leaves a
  small mark, and both fade after a few seconds. You can still write in the chat. The presenter's clicks work as usual;
  the "Draw" button makes them draw instead.
- People you invited see only the projects you invited them to. On anything else, such as Settings, their window says
  that you are on something they can't see, until you move on.
- Text you type but have not sent or saved is not shown to the others.

**Session panel** (opens under the selected session)
- The session's live terminal in the main area; you can type into it.
- Agents, each showing its transcript. An agent running in its own tmux pane has a message
  field under its transcript, and a research agent's page (its name starts with `research-`) shows only its question,
  its answers and your messages, as a conversation.
- An agent's Raw prompt tab shows what it started with. The tab's name is followed by a small ring and the number of
  characters from Harness's rules, the persona, the instruction files and the first message, without Claude Code's own
  text; hover over the tab for each source's characters and lines, and, once the tab has been opened, the first
  request's size before and after trimming. It turns amber from 20,000 characters and red, with the ring full, from
  40,000. On a phone the drop-down's Raw prompt entry gives the number of characters. The tab shows two columns: the
  first request before Trim prompts cut it on the left, with
  the cut lines coloured, and after it on the right, with the added lines coloured and each part named by its source
  ("Claude Code's own" for text from none). A phone shows one side at a time, with a Before / After switch. When
  Harness kept no copies (Trim prompts off, a DeepSeek account, an older version, or a GitHub runner that could not
  run the proxy), the tab says why and shows the prompt rebuilt from the files. People you invite see this tab on
  queue items, never on conversations.
- New item and Conversation buttons above every page of the project. New item opens the same box as the queue
  column and adds the item to the project's queue. Conversation starts a conversation with its own Claude, outside
  the queue; its page opens by itself. Ask it for a new UI feature or a redesign and it agrees a mockup with you
  first (the `/harness:mockup` skill), then queues the work, which is built to match it.
- Project context: the repositories and folders linked to the project.
- Work: the open pull requests with their CI state and marks for your reviews and comments. A pull request with
  agents on it has an icon per agent at the right of its row, which shows them under it. Then come the agents and
  conversations with no pull request. An agent's tree icon shows the working tree it holds.
- Important files: the Markdown files in each project context and the `CLAUDE.md` files, shown rendered. With several project contexts they are grouped under a heading per project context.
- Local branches.
- With several project contexts, each of these lists covers all of them, and each row starts with its
  repository's folder name. Pull requests of different repositories on the same branch are shown
  together under the branch name.
- Click a heading to collapse its group in every session of the project: it shrinks to its icon and count, such as
  "(3)", in a row at the bottom of the panel, and turns red when something in it waits for you (a question from an
  agent, or a pull request ready to merge). Click it to open the group again.
- A new project starts with only Project context open; the other groups open as they fill once a project context is
  added.

![The page of a research agent: its question, an answer with a table of card decline codes, a follow-up message and its answer, and a message field at the bottom](screenshots/research-agent.png)

**Pull request view**
- The diff with syntax colouring, the description, and an "Open on GitHub" button.
- Merge, Update and merge, Update branch, Ready for review, the Code quality menu, and the Review menu with LGTM and Request changes.
- One bar for the checks: how many passed, failed or are running. Click it for every check; failed ones are always listed.

![The Harness window with a pull request open: its title, buttons, branch and diff in the middle, the queue on the right](screenshots/pull-request.png)

## What it changes outside the app

- **Each worker and conversation** runs `claude` in its own tmux pane; a worker works in its own git
  working tree under `~/harness-harness/worktrees/`.
- **Each Claude session it starts** gets a status line and a `StopFailure` hook (through `--settings`)
  that run the Harness binary, which writes the account's usage percentages and reset times to the
  `usage` folder in the app's data folder; the status line you set up yourself still runs and shows.
- **Request changes** on a file adds your text to the project's queue. On a pull request it types your
  text into the terminal of the worker kept for that pull request while its checks run, and otherwise
  adds a task for it at the front of the queue. On a queued item it sends your text and the current brief
  back to the triager, which writes a new brief; the item then goes to the bottom of the queue.
- **Comments on a queue item's pull request** go to the item's worker, as failed checks do: the worker still running
  gets them, and otherwise the same item goes back in the queue for a new worker on the same branch. Only comments from
  people with write, maintain or admin access to the repository count, you included, and inline comments and reviews
  from bots; a bot's plain comment in the conversation, such as a coverage or deploy notice, does not. Resolved
  threads, approvals and pending reviews are left out. The worker checks each comment against the code, fixes the
  correct ones, replies to every one with `harness-command comment reply` and resolves the threads it fixed; those it
  disagrees with stay open for you. Its replies go out under your login with a hidden marker, so Harness does not take
  them for new comments, while your own comments still count. Until the worker has replied, or its turn ends, it is
  kept and the pull request does not merge, by Harness or GitHub's auto-merge. Pull requests no queue item opened,
  and comments from anyone else, are left to you.
- **Merge** squash-merges with `gh pr merge`. "Update and merge" updates the branch on
  GitHub and can switch on GitHub's auto-merge, which merges later even if the app is closed.
- **Automerge**: Harness merges the pull request of a task with `Automerge: yes`, or of a Code quality task, once
  its checks pass and its worker has finished, whatever branch it merges into. It waits while a question for you is
  open: a section of the description headed "Question for …" or "Questions for …", or a question the worker asked
  you in its chat. Until then the pull request does not count as ready to merge. The hold ends once you have
  answered in the chat and the worker has dealt with the answer and removed that section, or when you press Merge. In a Production project it also waits
  for the screenshots of an interface change (see Production above).
  The triager answers `Automerge: no` for an x-large task, one touching security, cloud infrastructure, releases or CI,
  and one that adds or significantly changes an interface (a new screen, dialog, wizard or flow, or a lot of new
  wording), so you can try it first. Small interface fixes can still automerge. An `Automerge:` line you write wins.
- **Update branch**, **Ready for review** and **LGTM** change the pull request on GitHub without
  asking first. "Add me as reviewer and LGTM" also adds you as a reviewer.
- **After a merge**, including one made outside the app, it fast-forwards the local default branch,
  deletes the merged branch on GitHub and locally, and removes its working tree, leaving any of them
  that has changes the merge does not contain.
- **After a merge** Harness does this clean-up itself and starts no agent for it. Each step it could
  not do shows with the reason: after the Merge button, on the merged pull request's page until you
  close it; after a merge made elsewhere, in the Pull requests list until you dismiss it.
- **Flipping Prototype / Production** applies to workers started after the flip; running workers keep
  their rules.
- **Move to CLAUDE.md** adds a task to the queue that moves the instructions into `CLAUDE.md`.

## Updates

An installed Harness keeps itself up to date. A few seconds after it starts, and every 10 seconds,
it asks GitHub for this repository's latest release. When that is newer than itself, the version
line at the bottom of the sidebar shows a button with the new version number, and a "?" that lists
what is new. Nothing is downloaded yet. It keeps asking while that button shows: when an even newer
release comes out, the button shows the newer number.

With **Restart for new versions** on, in Settings → General, Harness does the update by itself. It is off until you switch it on.

Clicking the button, on the Mac or on your phone, downloads the newest release's `.dmg`, checks it,
puts the app inside in place of the installed one, and restarts Harness into it. If any step
fails, Harness keeps running the version it has, the reason shows on the version line, and the
button stays so a click tries again.

Before the app inside replaces the installed one, Harness checks that the download matches the
checksum GitHub lists for it, that it contains `Harness.app` with this app's bundle identifier and
the release's version, and that its code signature is intact (`codesign --verify --deep --strict`).
There is no signature of our own: the download is trusted because GitHub serves it over HTTPS from
this repository's releases. Anyone who can publish a release here can put any app on every Mac
running Harness.

## Where the data lives

| What | Path |
| --- | --- |
| Database (macOS) | `~/Library/Application Support/dev.harness.desktop/harness.db` |
| Database (Linux) | `~/.local/share/dev.harness.desktop/harness.db` |
| Rules files | `rules.md` and `rules-<project id>.md`, next to `harness.db` |
| Usage of each Claude account | `usage/<account>.json` and `usage/<account>.hit`, next to `harness.db` |
| Tokens of added Claude accounts | the macOS Keychain, service `dev.harness.desktop.claude-token` |
| Secrets pasted for an agent, for up to 10 minutes | `harness-secrets` in your user's temporary folder (`$TMPDIR`) |
| Photos and files attached to a text chat's reply, until sent or removed (emptied at start-up) | `outgoing-files/`, next to `harness.db` |
| Project folders | `~/harness-harness/projects/<project id>` |
| Build caches of the working trees | `~/harness-harness/caches/wt-<n>` |
| Temporary files of each agent | `~/harness-harness/temporary/<agent name>` |

**What Harness deletes by itself.** At start-up and every half hour:
- the build cache of a repository its working tree left an hour ago or more, and a build cache in use by a working tree
  once it is over 8 GB; never while a program has a file open in it
- Go's build cache over 10 GB, and uv's package cache over 5 GB
- once a night, from 3:00, the temporary folders of agents whose item is archived

With less than 25 GB free, it also removes the build caches and other git-ignored files of free working trees, every half
hour, or every five minutes below 10 GB. A Postgres database an agent named with `harness-command server --database`
is dropped when that server is stopped.

To start over with no projects, quit the app and delete `harness.db`. The app never deletes a
project folder, and renaming or archiving a project leaves its folder in place. Repositories added
with "Add repository…" are cloned into the project folder.

## Known limits

- A timer on this Mac fires only while Harness is open; one it missed fires once when Harness opens.
- A session not started inside tmux cannot be shown.
- Each open terminal is an extra tmux client; with tmux's default `window-size latest`, typing in
  the app can resize the window in your other terminal.
- Rules and project instructions are read when a session starts; changes do not reach running
  sessions. Sessions you linked earlier never get them.
- The app never stops or renames a tmux session.
- Project context paths are compared as text, so a path reached through a symlink does not match.
- Cloud sessions show only their terminal: no working mark, agents or panel.
- Session and transcript details come from Claude Code's undocumented files under `~/.claude`, so a
  Claude Code update can break them.

## Keyboard use

Every control can be reached with Tab. Shift+F10 or the context-menu key on a project row opens its
☰ menu. Inside a terminal, Tab goes to tmux; click the sidebar to leave it.
