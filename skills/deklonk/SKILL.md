---
name: deklonk
description: Take a pull request and, for every function it changed or added, pin it with tests, prove the tests with mutation testing on the changed lines, refactor the changed code where the function scores CRAP 10 or more, clean the names, and open one PR for review. Usage - /deklonk <pull request number or URL>, or /deklonk worst function for the project's worst code.
---

# deklonk

For each **target**: **pin** its behaviour with tests, prove the pin with mutation
testing, and only then, where it scores CRAP 10 or more, reshape the code without changing
what it does. Each step ends at a gate that must pass before the next starts.

The two modes differ in their targets and in the **lines in scope**, the only lines that
are mutated and refactored:

| | `changed functions` (a pull request) | `worst function` |
| --- | --- | --- |
| Targets | every function the pull request changed or added | the project's worst function |
| Lines in scope | the lines the diff added or changed | every line of the target |

The accepted cost for `changed functions`: mutation testing does not check the unchanged
lines of a changed function, and they are not refactored. `worst function` runs do both.

Tools: `crapper` (CRAP per function, worst first) and `mutator` (mutation testing). Run
both from the directory holding the targets' build file (`go.mod`, `package.json`,
`Cargo.toml`).

## Commands

These are all the `crapper` and `mutator` commands. Do not run `--help` or read the READMEs.

- Score functions (minutes; exits 0). Columns `Function Namespace CC Cov% CRAP`, worst first:

      crapper <file>... > /tmp/deklonk-crap.txt 2>&1

- Header and the targets' rows (`Namespace` tells same-named functions apart):

      grep -E '^(Function|<name>|<name>) ' /tmp/deklonk-crap.txt

- Count mutation sites, instantly, no tests run:

      mutator --scan <file>

- The lines in scope of a file, as `12,13,40`, in their current positions. For `changed
  functions`, `<base>` is the commit the pull request started from
  (`git merge-base origin/<base branch> HEAD`):

      git diff -U0 <base> -- <file> | awk '/^@@/ { split($3, at, ","); n = at[2] == "" ? 1 : at[2]; for (i = 0; i < n; i++) printf "%s%d", sep++ ? "," : "", substr(at[1], 2) + i }'

  For `worst function`, for each target and each function extracted from it, joined with
  commas:

      seq -s, <first line> <last line>

- Mutate the lines in scope of one file. Exits 0 all killed, 2 tests fail with no mutant,
  3 a mutant survived. Before each run on a Rust file, `touch` it. `<name>` is the file's
  name. Steps 4 and 5 give the other options (`--mutate-all`,
  `--test-command '<test command>'`):

      mutator --no-coverage --max-workers 1 --lines <n>[,<n>...] [options] <file> > /tmp/deklonk-mutate-<name>.txt 2>&1; echo "exit=$?"

- Only the survivors, as `SURVIVED  src/foo.ts:18 ?? -> ||`. Reads a remote run's
  `mutator-report/<file>.txt` too:

      grep '^SURVIVED ' /tmp/deklonk-mutate-<name>.txt

**Always pass `--no-coverage` and `--lines`.** Without `--no-coverage`, mutator first runs
the whole test suite with coverage, for minutes per file; step 4 checks the coverage of
the targets itself. Without `--lines`, a run also tests every line that earlier runs left
out. Work the numbers out again before each run that follows a change to the file: a seam,
a removed operator or a refactor moves the lines.

**Why `touch` a Rust file.** mutator stops a mutant after 10 times the length of the
unmutated run and counts it as killed. When that run has nothing to compile, this is too
short to compile a mutant, so mutants count as killed without being tested. The `touch`
makes the unmutated run compile the file too.

**Waiting.** Run it in the foreground with a Bash `timeout` of 600000 when it fits in 10
minutes. Otherwise use `run_in_background`, end your turn and read the report when the
completion notice arrives. Never wait with `pgrep`, `sleep` or a loop.

## On a GitHub runner

This section applies when the environment variable `GITHUB_ACTIONS` is `true`. Nobody
answers questions there.

**With an item number and a brief** in your first message, you are a Harness worker.
Follow the steps the brief names, with these changes:

- **Tools:** all are installed; skip step 0. `gh` is signed in.
- **Branch:** work on the new branch when the brief has you make one, else on your item's
  own; skip step 2.
- **Mutate:** run every `mutator` command on this machine, never through `mutate.yml`,
  which your GitHub login may not start. For a Rust file, put
  `CARGO_TARGET_DIR="$PWD/target"` in front of `mutator`, so it reuses the compiled
  dependencies, and keep `--max-workers 1`: two workers would share one build folder. For
  other files, use `--max-workers 2`.
- **Committing:** commit and push each time a gate passes, as the runner can be replaced.
- **Pull request:** open one when the brief says so, else use your item's own.

**Without them**, the workflow `.github/workflows/deklonk.yml` started this run. Follow
the steps below with these changes:

- **Tools:** all are installed; skip step 0. There is no GitHub login: read the pull
  request's diff from the file the request names. `<base>` is the commit it names.
- **Branch:** stay on the checked-out branch and commit there. Skip step 2.
- **Continuing:** when `git log` shows an earlier run's commits by `github-actions[bot]`
  that pin a target and no refactor commit after them, that target is this run's: score
  its file only, take the before numbers from the pinning commit's message, and carry on
  with step 4.
- **Mutate:** run every `mutator` command on this machine, never through `mutate.yml`,
  with `--max-workers 1` for a Rust file, as `CARGO_TARGET_DIR` gives all workers one build
  folder, and `--max-workers 2` for others.
- **Waiting:** run everything in the foreground, with a Bash `timeout` of up to 1200000
  (20 minutes). The run ends with your turn, and is cut off after 45 minutes. mutator
  records its results only when it ends, so when a file needs longer than 20 minutes, give
  it a part of the lines at a time.
- **Committing:** commit only when a step says so, once its gate passed: the workflow
  pushes every commit you leave, also after a stop. Do not push. The runner is deleted
  after the run, so on a stop also commit the new tests that pass. Put each target's
  before numbers in the message of the commit that pins it.
- **Pull request:** open and edit none. Answer with an `outcome` and a `message` for the
  agent that does:
  - `changed`: what changed in two sentences, the before/after table of step 7, targets
    skipped or dropped, and bugs left alone.
  - `nothing to change`: there was no target, or no `worst function` scores 10 or more.
  - `stopped`: a gate did not pass. Say which one, why, and what is committed.

## 0. Prerequisites

Check that `crapper`, `mutator` and the `clean-code` skill are installed. When the
repository has `.github/workflows/mutate.yml`, mutator runs on GitHub Actions (step 4),
so check for `gh` in place of a local `mutator`. If one is missing, tell the user which
and ask before installing:

- `crapper`: clone github.com/unclebob/crapper and put a launcher on PATH that runs
  `exec <clone>/crapper "$@"`.
- `mutator`: clone github.com/unclebob/mutator next to the `crapper` clone and add a
  launcher the same way.
- `clean-code`: copy `skills/clean-code` from github.com/sickn33/agentic-awesome-skills
  to `~/.claude/skills/clean-code`.

## 1. Target

The targets are the functions in the pull request's diff (`gh pr diff <n>`); never pick
one outside it. In each module that holds a target, score the
files holding the targets with the `crapper` and `grep` from Commands.

For `worst function` there is no pull request: run `crapper` over the project's code, in
each module with a build file, and take the function with the highest CRAP score. When
several of the worst functions sit in one file, take that file. If no function scores 10
or more, change nothing and say so.

Tell the user the list and carry on without approval.

When a target is too big and tangled to take on in one PR, do not ask: skip it and tell
the user why. For `worst function`, take instead the 2 or 3 functions in its file scoring
10 or more with the fewest branches that step 3 can cover to 100%, and tell the user which.

For `worst function`, when that leaves no target in the file, or step 3 drops them all,
go on to the next-worst function in another file. Repeat until a target passes step 3 or
no function scoring 10 or more is left. List every function passed over, and why.

**Gate:** named targets, each with before numbers: branches, coverage, CRAP.

## 2. Branch

If Harness gave the run a working tree, work there and never run `git worktree add`.
Run `harness worktree <branch>` with a Bash timeout of 10 minutes, and again if it ends
with "Still waiting". Reinstall ignored files (`node_modules`, build output) before
running tests. Otherwise work on a new branch, following the repo's rules.

## 3. Pin (test files, plus at most a trivial seam)

Write tests through each target's existing entry points, asserting on what a caller can
observe: output, return values, error text, requests made, files written. Mock whatever
stands in the way (transport, clients, clock, `HOME` and config paths, stdout). Every
test runs in a temp directory, so default paths never hit a tracked file.

If a line is unreachable without touching production code, a trivial seam is allowed: a
few lines that change no behaviour, such as making a hard-wired dependency a variable
with the same default. It gets its own commit before the tests.

If 100% is still out of reach, drop that target entirely (tests and seam) and tell the
user which line blocked it.

**Gate:** 100% coverage for each target. Commit.

## 4. Mutate (test files, plus the removal of redundant operators)

**Where mutator runs.** When the repository has `.github/workflows/mutate.yml`, every
`mutator` command in steps 4 and 5 is a **remote run** on GitHub Actions; otherwise run it
on this machine as written. A remote run takes the same choices as `-f` inputs:

| Local | Remote run |
| --- | --- |
| `<file>` | `-f files='<path from the repository root>'` |
| run from the folder holding the build file | nothing: the workflow runs from the repository root, and mutator runs each file's tests from that folder |
| `--test-command '<test command>'` | `-f test-command='<test command>'` |
| `--mutate-all` | `-f mutate-all=true` |
| `--lines <n>[,<n>...]` | `-f lines=<n>[,<n>...]`: they apply to every file of a run, so start one run per file |
| `--no-coverage` | left out: the workflow always passes it |
| `--max-workers 1` | left out: the workflow sets its own worker count |

A remote run tests the pushed branch, so commit and push the tests first. Then:

1. `gh workflow run mutate.yml --ref <branch> -f files='…' -f lines=… [other inputs]`
2. `gh run list --workflow mutate.yml --branch <branch> --limit 1 --json databaseId,createdAt`
   gives the run's id; repeat until it lists a run created after step 1. Only then start
   the next file's run: the runs of different files go on at the same time.
3. `gh run watch <id> --exit-status`, in the background. It fails when the tests fail
   without a mutant, when mutator breaks, and when a `mutate-all` run kills no mutant at
   all, as the test command may then run no test of the file. Other survivors pass.
4. `gh run download <id> -n mutator-results -D /tmp/deklonk-mutate-<id>`. The survivors
   are in `mutator-report/<file>.txt` there, one report per file.
   Print them with the survivors `grep` from Commands.

The workflow keeps mutator's record of killed mutants per branch and file between runs, so
a run without `mutate-all` skips the mutants already killed, as it does locally.

**Test command.** Every mutant runs the test command once, so give `mutator` one that runs
only the tests covering the targets: the tests step 3 wrote, plus the existing tests that
call a target. For example:

- Go: `go test -count=1 -failfast -run '^(TestFoo|TestBar)$' ./internal/pkg/`
- vitest: `npx vitest run src/foo.test.ts src/bar.test.ts`
- cargo: `cargo test foo::tests::` (a test-name filter)

Before mutating, check that this command alone covers each target 100%, the gate step 3
uses. Run it with coverage and read each target's lines:

- Go: `go test -count=1 -run '<same names>' -coverprofile=/tmp/deklonk.out ./internal/pkg/ && go tool cover -func=/tmp/deklonk.out`
- vitest: `npx vitest run <same files> --coverage --coverage.include=<target file> --coverage.reporter=text`
- cargo: `cargo llvm-cov --show-missing-lines -- <same filter>`

If a target line is missed, widen the command (more test names or files) until none
is. This check is what guards against uncovered lines: with `--no-coverage`, mutator does
not look for them. A narrower test set can only let more mutants survive, never kill one the full suite
would not, so no gate gets weaker.

**First run** for each file holding a target, on its lines in scope, with `<test command>`
in single quotes. A file whose diff only deletes lines has none: there is nothing to
mutate, so skip it.

    mutator --no-coverage --max-workers 1 --mutate-all --lines <lines in scope> --test-command '<test command>' <file> > /tmp/deklonk-mutate-<name>.txt 2>&1; echo "exit=$?"

Wait as Commands says, then print the survivors with its `grep`.

**Survivors.** A survivor in a target may be killed by a test outside the narrow
command. Run its line once with the full suite (no `--test-command`) before writing a
test for it:

    mutator --no-coverage --max-workers 1 --lines <n>[,<n>...] <file> > /tmp/deklonk-mutate-<name>.txt 2>&1; echo "exit=$?"

Kill each mutant that still survives by asserting the exact value, count or error, then
**rerun** the lines in scope without `--mutate-all`:

    mutator --no-coverage --max-workers 1 --lines <lines in scope> --test-command '<test command>' <file> > /tmp/deklonk-mutate-<name>.txt 2>&1; echo "exit=$?"

Repeat survivors and rerun until none is left on a target's lines in scope.
`--mutate-all` belongs on the first run only: it tests again every mutant earlier runs
already killed. Without it, `mutator` tests every mutant on the given lines except those
killed earlier in a function whose text has not changed since.

**A mutant no test can kill** behaves exactly like the original for every input the code
can receive, so the operator it changes does nothing there: a `?.` on a value that is
always set, a `??` whose left side is never empty text. Show that from the code, naming
the line that guarantees it. Then remove the redundancy in the production code, a few
lines that change no behaviour, in a commit of its own before the refactor, work out the
lines in scope again, and rerun.
Never count such a mutant as killed. If the redundancy cannot be removed, stop.

One worker, not the default of one per core: each worker builds the project in its own
directory, so one per core ran out of memory
([#493](https://github.com/AI-Centurion/harness/pull/493)), and on a Rust
crate two workers took twice as long as one. This applies to local runs only.

Afterwards `git status` shows no modified production file, and the only production
commits are the ones above that remove a redundancy.

**Gate:** every mutant on each target's lines in scope killed. Commit.

## 5. Refactor (production files only)

Only targets scoring 10 or more; the rest skip steps 5 and 6. Extract one function per
case or job until each such target and everything extracted from it score under 10. Move
or reshape only lines in scope. When a changed function would still score 10 or more
because of code the pull request did not change, leave the function as it is and report
it. Other functions in the file are out of scope. Behaviour stays byte-identical; tests run
after each extraction and are frozen for this commit. Record bugs found for the PR and
leave them.

Work out the lines in scope of each file you changed again; they now include the extracted
functions. Rerun `mutator` on them, without `--mutate-all`, using the test command from
step 4 (widened if an extracted function's lines are not covered by it), as a remote run
when step 4 used one:

    mutator --no-coverage --max-workers 1 --lines <lines in scope> --test-command '<test command>' <file> > /tmp/deklonk-mutate-<name>.txt 2>&1; echo "exit=$?"

This tests the lines in scope of every function whose text changed, which includes every
extracted function. Print the survivors as in step 4. Treat a new survivor
as in step 4: one full-suite run of its line, then a test. Kill it in a separate test-only
commit.

Score the changed files again with the `crapper` and `grep` from Commands, naming each
target and extracted function.

**Gate:** every refactored or extracted function under 10 at 100% coverage; every target
left at 10 or more reported; every mutant on the lines in scope killed; tests pass; no
test file changed in the refactor commit.

## 6. Clean

Run the `clean-code` skill on the functions step 5 created or changed, nothing else.
Names are verb then object, chosen from the body (`refuseDuplicate`), and no two names
in the file differ by only a letter or a plural. Tests change only for renames.

**Gate:** tests pass, step 5 scores hold, behaviour and `--help` unchanged. Commit.

## 7. One PR

Push one PR, commits in step order, keeping `.metrics/` and `target/` out. The body, for
a reviewer who has seen none of this: what changed in two sentences; the commits, each
marked tests-only or production-only (a seam or a removed redundancy says what and why); a before/after table
with a row per target and per extracted function, columns function, branches, coverage,
CRAP and mutants caught/total on the lines in scope (count the `KILLED` and `SURVIVED`
lines of the report), noting any target skipped, dropped, or left at 10 or more because of
unchanged code; bugs left alone; what was and was not checked. Give `before → after`
only for a function step 5 refactored, else the values at the end.

Reply to the user with the PR link and the table in full. Merging is theirs.

## Model

Do not run this work on Fable.
