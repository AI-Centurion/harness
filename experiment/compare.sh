#!/bin/bash
export LOG="$RUNNER_TEMP/cargo.log"; : > "$LOG"
case $VARIANT in *one|shared*) workers=1 ;; *) workers=2 ;; esac
cargo="$GITHUB_WORKSPACE/experiment/logged-cargo.sh"
one_file() { # label, file, lines, cargo arguments
  s=$(date +%s); echo "RUN $1 $2" >> "$LOG"
  [[ $VARIANT == shared-touch* ]] && touch "$2"
  mutator --no-coverage --mutate-all --max-workers $workers --lines "$3" --test-command "$cargo $4" "$2" > "$RUNNER_TEMP/$1.txt" 2>&1; code=$?
  [[ $VARIANT == shared-touch* ]] && touch "$2"
  { echo "DONE $1 exit=$code $(( $(date +%s) - s ))s"; grep -E '^(KILLED|SURVIVED)|failed for' "$RUNNER_TEMP/$1.txt"; df -h --output=used,avail / | tail -1; du -sh target "$RUNNER_TEMP/mutation-builds" 2>/dev/null; } >> "$LOG"
}
free -g | sed -n 2p >> "$LOG"; nproc >> "$LOG"
P=; Q=
[[ $VARIANT == *package* ]] && { P="-p harness"; Q="-p harness-core"; }
one_file app src-tauri/src/queue/report.rs 19,31,36,75 "test $P -- queue::tests::report::a_pull_request_is_deklonk_work"
one_file core harness-core/src/run_on_github/workflows.rs 33,35,37 "test $Q -- run_on_github::workflows"
one_file core-other harness-core/src/run_on_github/result.rs 32,33,35 "test $Q -- run_on_github::"
one_file app-again src-tauri/src/queue/report.rs 19,31,36,75 "test $P -- queue::tests::report::a_pull_request_is_deklonk_work"
echo "RUN tree afterwards" >> "$LOG"
$cargo test $Q -- run_on_github:: > /dev/null; $cargo test $P -- queue::tests::report > /dev/null
cat "$LOG"
