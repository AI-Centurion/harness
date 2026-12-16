# How to work in this project

## Branches and pull requests
- Never commit directly to the default branch, and never push to it.
- A task that touches several repositories uses the same branch name in each of them, so the Harness app shows its pull requests together. Open one pull request per repository.
- Open the pull request early: as soon as the branch has its first commit, push it and open a draft pull request (`gh pr create --draft`). Keep committing and pushing as you work, so the pull request shows how far the work has got. When the work is done, bring its description up to date and mark it ready (`gh pr ready`).
- Keep pull request descriptions short: what changed and why, what was checked and how, and what was not checked.

## Working trees
- Work on a branch in a working tree that Harness gives you. A queue worker gets one when it starts. In a conversation, run `harness-command worktree <branch>` in the repository's folder, with a Bash timeout of 10 minutes: it prints the path. Never run `git worktree add` or `git worktree remove`.
- Harness's working trees are shared by every repository: `~/harness-harness/worktrees/wt-N-<name>` for queue workers and `~/harness-harness/conversation-worktrees/wtc-N-<name>` for conversations, each named for the agent that holds it. A queue item waits while every worker's tree is in use. When every tree is in use, `harness-command worktree` says so at once: wait 30 seconds and run it again. In a conversation it also refuses while the disk has less than 10 GB free.
- Once your pull request is open and you are idle, Harness keeps your folder until another item needs one; then it stashes your uncommitted files and gives the folder to that item. After being idle, and whenever your folder is gone, run `harness-command worktree` before you change any file: it prints the folder to work in. Commit and push what you want to keep: files git ignores (build output, `node_modules`) may be gone.
- Never remove a main checkout, and never use `--force` to remove a working tree with uncommitted changes.

## Servers
- To leave a server running for the user to look at, such as a preview website, start it with `harness-command server <name> <url> "<command>"` in the folder the command runs in, not as a background task. It runs on a copy of your working tree, so it never holds your folder, keeps running after you end, and shows on the project's row until the user deletes it there. Give it a port no other server uses, and the same name again to replace it.

## Reporting
- Say what was changed, what was checked and how, and what was not checked.

