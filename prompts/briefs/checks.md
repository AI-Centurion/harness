## Files

## Approach
The checks of pull request #{{number}} ({{title}}) failed: {{failing}}. {{detached}}

Read the failed runs with `harness-command pr` in the pull request's working tree (it prints each check's result and the failing lines of each failed job's log), find the cause, fix it, run the check locally, commit, and push with `git push origin HEAD:{{branch}}`. To wait for the checks after a push or a re-run, run `harness-command pr --wait` with `run_in_background`, end your turn, and go on when it ends. If the pull request did not cause the failure (a flaky run, an outage, or a failure also on the default branch), change no code: re-run it once with `gh run rerun <run id> --failed` and say so in the report. Never weaken or skip a check. Open no new pull request; report `done` with #{{number}}.

