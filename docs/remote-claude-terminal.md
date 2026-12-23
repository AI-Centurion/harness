# A Claude on GitHub Actions that Harness sees as a local terminal

Brief from a discussion on 2026-12-23. It is an idea with one test, not a committed design.

## Goal
Run a task's Claude on a GitHub Actions runner instead of on the Mac, and still watch it and type to it from
Harness, to unblock it when it gets stuck.

## Idea
Harness starts a worker by running a `claude` command in a local tmux session. Run a thin proxy there instead. It
carries the screen and keyboard of a Claude running on the runner, through the Cloudflare relay. Harness needs no
second copy of itself on the runner, no pairing page and no virtual screen.

## The test (this branch)
Show that a runner can start Claude, the Mac can show it in a tmux window through the relay, and a typed reply
arrives. Files in `experiments/remote-terminal/`; how to run it is in its README.

- The Mac proxy takes the relay's Mac seat (it holds the room's key). The runner joins as a device.
- It uses a **separate test deployment** of the unchanged relay, as a relay serves one room and the real one is the
  phone connection's.
- Terminal bytes are encrypted with a key that only the Mac and the workflow's secrets hold.

## Result (2026-12-23)
It works: an interactive Claude on the runner was shown in a tmux session on the Mac and could be typed to.

- The relay needed no code change.
- The first try crashed after 30 seconds: the relay answers the keep-alive ping with plain `pong`. Fixed.
- A fresh runner stops at Claude's first-run screens (text style and so on). The real thing has to set those up
  beforehand.
- Not tried: Harness itself running the proxy, any item in the table below, a long session, a dropped connection.

## Beyond the test
| Harness uses | What the proxy or runner must do |
|---|---|
| The worker's report file (done, failed or brief wrong) | Copy it back to the Mac |
| Claude's transcript file, for turn status and usage | Keep a local copy up to date |
| Signals Claude Code sends when a turn ends or a limit is hit | Replay them locally |
| `harness-command` (tests, secrets, new tasks) | Forward the calls, or remove them from the remote agent's instructions |
| A local tmux session that stays open while the worker lives | Survive dropped connections and reconnect |

This list comes from reading how workers are started and checked, not every file Harness reads.

- **Relay:** in the real design the runner joins the Mac's own relay as a new kind of device that can exchange only
  its own task's traffic. It must never get a phone's access, which can control the Mac.
- **Limits:** a job on GitHub's machines ends after six hours, including time spent waiting for a reply.
- **Terms:** GitHub's [Actions terms](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features#actions)
  allow building and testing the repository's software, and prohibit use "as a remote desktop". Logging in to
  unblock an agent is a grey area. Each project's tasks must run on its own repository's runners.
- **Public repository:** nothing from the terminal may reach the Actions log.
- **Size (a guess):** large. The screen and keyboard are the small part.

## Other ways considered
- **Queue item T1913:** tasks with automerge run unattended on Actions, with no terminal. Rated extra large; still
  in the queue as written.
- **Stop and ask:** the run commits, writes its question and ends; a new run continues with the answer. No remote
  session and no six-hour wait, but no watching or interrupting.
- **The whole of Harness on the runner:** a second database and queue, a virtual screen, pairing on each run.
- **A rented Linux machine over SSH:** no six-hour limit or public log; costs money.
- **Claude Code's telemetry:** output only. **Claude Code's Remote Control:** does not work with an Actions token.
