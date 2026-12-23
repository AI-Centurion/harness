# A Claude on GitHub Actions that Harness sees as a local worker

Brief from a discussion on 2026-12-23. It is an idea with one test, not a committed design.

## Goal
Run a task's Claude on a GitHub Actions runner instead of on the Mac, and still watch it and type to it from
Harness, to unblock it when it gets stuck.

## Idea
Harness starts a worker as a `claude -p` process that reads JSON lines from an inbox file and appends what Claude
prints to an outbox file. Run a thin proxy in its place. It carries those two streams to and from a Claude running
on the runner, through the Cloudflare relay. Harness needs no second copy of itself on the runner.

## Tests (this branch)
Files in `experiments/remote-terminal/`; how to run the second is in its README. Both use a **separate test
deployment** of the unchanged relay, as a relay serves one room and the real one is the phone connection's. The Mac
takes the relay's Mac seat (it holds the room's key), the runner joins as a device, and messages are encrypted with a
key that only the Mac and the workflow's secrets hold.

### 1. An interactive terminal (2026-12-23): works
An interactive Claude on the runner was shown in a tmux session on the Mac and could be typed to. The first try
crashed after 30 seconds, as the relay answers the keep-alive ping with plain `pong`. A fresh runner stops at
Claude's first-run screens. This assumed Harness runs workers in tmux, which it no longer does.

### 2. Standing in for a worker: works (2026-12-22)
`take-over.mjs` waits for Harness to start an item's worker, then puts the proxy in its place. From a real runner,
with the installed app: the question reached Harness, the answer reached Claude, the report came back as `done` and
Harness closed the worker, which ended the run.

The first try found two faults, both fixed:
- The Transcript tab stayed empty, as Harness reads Claude's session file. The runner now sends it to the Mac.
- No command ran, as Claude's sandbox needs `bubblewrap`, `socat` and user namespaces on the runner.

Seen but not fixed:
- The runner's Claude falls back from `auto` to the default permission mode while its environment is scrubbed, so a
  tool outside the allowed list would ask.
- When the stand-in died, Harness restarted the worker on the Mac with `--resume`. The session had only run on the
  runner, so `claude` exited at once, and its `tail` kept the process group alive. The item stayed "being worked on",
  holding a working tree, until deleted. A real remote worker must be restarted remotely.
- Cancelling a run counts as a failed check on the pull request, and Harness queued a task to fix it.

Not tried: a long session, a dropped connection, a task that pushes or opens a pull request.

## Decisions for the real feature (2026-12-22)
- **Where a task runs** is separate from whether it automerges. For each task the triager recommends GitHub or the
  Mac, and Harness asks the user, as it already does for automerge. No rules for the recommendation yet.
- **No secrets on the runner:** asking the user for one is disabled there (left out of the instructions and refused by
  `harness-command`). The run still holds the Claude token.
- **A task that turns out to need a secret or the Mac** stops and asks the user.
- **GitHub access:** a GitHub App, whose private key Claude never gets; each run has a short-lived token.
- **First version:** the Harness project only.

## Beyond the test
| Harness uses | What the proxy or runner must do |
|---|---|
| The worker's report file (done, failed or brief wrong) | Copy it back to the Mac |
| Claude's transcript file, for turn status and usage | Keep a local copy up to date |
| Signals Claude Code sends when a turn ends or a limit is hit | Replay them locally |
| `harness-command` (tests, secrets, new tasks) | Forward the calls, or remove them from the remote agent's instructions |
| A process that stays alive while the worker lives | Survive dropped connections and reconnect |

This list comes from reading how workers are started and checked, not every file Harness reads.

- **Relay:** in the real design the runner joins the Mac's own relay as a new kind of device that can exchange only
  its own task's traffic. It must never get a phone's access, which can control the Mac.
- **Limits:** a job on GitHub's machines ends after six hours, including time spent waiting for a reply.
- **Terms:** GitHub's [Actions terms](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features#actions)
  allow building and testing the repository's software, and prohibit use "as a remote desktop". Logging in to
  unblock an agent is a grey area. Each project's tasks must run on its own repository's runners.
- **Public repository:** nothing Claude says may reach the Actions log.
- **Size (a guess):** large. Passing the two streams is the small part.

## Other ways considered
- **Queue item T1913:** tasks with automerge run unattended on Actions, with no terminal. Rated extra large; still
  in the queue as written.
- **Stop and ask:** the run commits, writes its question and ends; a new run continues with the answer. No remote
  session and no six-hour wait, but no watching or interrupting.
- **The whole of Harness on the runner:** a second database and queue, a virtual screen, pairing on each run.
- **A rented Linux machine over SSH:** no six-hour limit or public log; costs money.
- **Claude Code's telemetry:** output only. **Claude Code's Remote Control:** does not work with an Actions token.
