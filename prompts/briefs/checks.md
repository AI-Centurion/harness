## Files

## Approach
The checks of pull request #{{number}} ({{title}}) failed: {{failing}}. {{detached}}

Read the failed runs, find the cause, fix it, run the check locally, commit, and push with `git push origin HEAD:{{branch}}`. Wait for the checks after a push or a re-run. If the pull request did not cause the failure (a flaky run, an outage, or a failure also on the default branch), change no code: re-run it once with `gh run rerun <run id> --failed` and say so in the report. Never weaken or skip a check. Leave the pull request's draft state and auto-merge as you found them: do not run `gh pr ready` or `gh pr merge`, and do not turn on auto-merge. This overrides the rule to mark the pull request ready when done. On a draft whose checks do not run, the local check is enough: do not wait for them. Open no new pull request; report `done` with #{{number}}.

