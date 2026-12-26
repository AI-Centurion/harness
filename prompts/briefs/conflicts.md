## Files

## Approach
These pull requests conflict with their base branches:
{{list}}
{{detached}}

Resolve them one at a time, in the order listed, each in the working tree named for it. Its own working tree is the one its branch was built in, with the branch checked out; one with none is resolved in your working tree, where you check its branch out detached with `git checkout --detach origin/<branch>` (the first such one is checked out already). In that tree: `git fetch origin`, `git merge --ff-only origin/<branch>` (GitHub may be ahead), then `git merge origin/<base branch>`. Resolve each conflict keeping the behaviour of both sides, run the project's checks, commit the merge as a normal commit on the branch and push with `git push origin HEAD:<branch>`. Make no other branch and no other working tree. Bring the base branch in by merging only: never rebase, never force push.

{{merge}}

Never merge a pull request whose description has a `Question for …` section, or whose worker asked the user something still unanswered in its chat: leave it open and say so in your report. The same goes, in a Production project, for one that changes interface files while its description has neither a picture nor a `No screenshots: …` reason.

Open no new pull request; report `done` with #{{number}}, and say in the report what you did on each pull request.
