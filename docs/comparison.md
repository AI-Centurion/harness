# Harness and Claude Code

Every session Harness shows is a Claude Code session. These tables list only what Harness adds to Claude Code.

## On the Mac

| Feature | Harness | Claude Code |
| --- | :---: | :---: |
| The open pull requests of all of a project's repositories in one list under the project, by default only the ones you wrote, are asked to review, have reviewed or commented on, or have checked out in a working tree; Show all adds the rest. Each shows its CI state and marks for your reviews and comments | ✅ | 🟡 |
| Merge, Update and merge, Update branch and Ready for review on any pull request in that list | ✅ | 🟡 |
| LGTM: approve a pull request on GitHub, adding yourself as a reviewer first if needed | ✅ | — |
| A Resolve conflicts button that hands a pull request's conflicts to the worker on it, or to a new task at the front of the queue | ✅ | 🟡 |
| A Code quality menu on a pull request made outside Production: Add unit test coverage, Split large files, Run mutation testing, Run clean code, or Run all, each adding a task that opens a pull request into its branch. A ✓ marks a step already run, which stays off until the branch gets a commit of its own | ✅ | — |
| After a merge, including one made on GitHub, the branch deleted on GitHub and locally, its working tree removed and the local default branch brought up to date | ✅ | 🟡 |
| After a merge, each clean-up step that failed and why, shown in the pull request view or the Pull requests list | ✅ | 🟡 |
| The local branches and linked working trees of all of a project's repositories in one list under the project, leaving out the default branch and any branch already listed as a pull request | ✅ | — |
| The `CLAUDE.md` and other Markdown files that steer a project's agents, in one list next to its sessions, so you can review them often | ✅ | 🟡 |
| A New item button that adds an item to the project's queue, and a Chat button that starts a conversation, with the conversation's draft kept through a reload | ✅ | 🟡 |
| A research agent's page as a conversation: its question, its answers and your messages, with a message field | ✅ | 🟡 |
| A Production switch per project that sends code review rules to its running sessions and adds them to new ones | ✅ | 🟡 |
| Several Claude accounts; on Automatic, a project's session moves to the next account at a usage limit, in the same conversation, and back once the first has usage again | ✅ | 🟡 |
| When an agent needs a key or password, a paste box for it; the agent gets only the path of a file that holds it, so the key never enters the chat or Claude's history | ✅ | 🟡 |

## On the phone

Compared with Claude Code on a phone: Remote Control and the Claude mobile app.

| Feature | Harness | Claude Code |
| --- | :---: | :---: |
| Reaches your Mac from any network through a relay on your own free Cloudflare account, encrypted end to end, with no Claude sign-in on the phone | ✅ | — |
| Notifications on the phone once you have left the Mac (no use of the Harness window for a minute), when something needs you: a worker or conversation asks a question, an agent asks for a key, or a pull request you wrote, review or have checked out becomes ready to merge | ✅ | 🟡 |
| Each project's open pull requests, by default only the ones you wrote, review, commented on or have checked out, with CI state | ✅ | 🟡 |
| Merge, Update and merge, and LGTM on a pull request | ✅ | — |
| Pasting a key an agent asked for, which goes to a file on the Mac and never into the chat | ✅ | — |
| New item and Conversation buttons, with the conversation's draft kept on the phone while the Mac cannot be reached | ✅ | 🟡 |
| A research agent's page as a conversation you can reply to | ✅ | — |

✅ has it · 🟡 has part of it · — does not have it

Harness runs Claude Code and needs it installed. The Claude Code column was checked against
[Claude Code's documentation](https://code.claude.com/docs) on 6 December 2026.
