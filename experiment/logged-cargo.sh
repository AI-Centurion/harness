#!/bin/bash
# logged-cargo.sh <cargo arguments>: runs cargo, picks the build folder for VARIANT, and logs what cargo did.
root="$GITHUB_WORKSPACE" where=tree
if [[ "$PWD/" == */target/mutation-workers/run-*/worker-*/* ]]; then
  where=$(grep -o 'worker-[0-9]*' <<< "$PWD"); run=$(grep -o 'run-[0-9a-f-]*' <<< "$PWD")
  case $VARIANT in
    folders*)
      export CARGO_TARGET_DIR="$RUNNER_TEMP/mutation-builds/$where"
      if [ ! -d "$CARGO_TARGET_DIR" ]; then
        mkdir -p "$CARGO_TARGET_DIR"
        [[ $VARIANT == *seeded* ]] && { s=$(date +%s.%N); cp -a "$root/target/debug" "$CARGO_TARGET_DIR/"; echo "SEED $where $(bc <<< "$(date +%s.%N)-$s")s" >> "$LOG"; }
      fi
      if [ "$(cat "$CARGO_TARGET_DIR/run" 2>/dev/null)" != "$run" ]; then
        [ -f "$CARGO_TARGET_DIR/run" ] && cargo clean -p harness -p harness-core -p harness-command 2>> "$LOG"
        echo "$run" > "$CARGO_TARGET_DIR/run"
      fi ;;
    shared*) export CARGO_TARGET_DIR="$root/target" ;;
  esac
fi
echo "START $where" >> "$LOG"; s=$(date +%s.%N); out=$(cargo "$@" 2>&1); code=$?
echo "CARGO $where $(printf %.1f "$(bc <<< "$(date +%s.%N)-$s")")s exit=$code deps=$(grep -c Compiling <<< "$out") own=$(grep -oE 'Compiling harness[a-z-]*' <<< "$out" | cut -c11- | tr '\n' ,) passed=$(grep -oE '[0-9]+ passed' <<< "$out" | awk '{n+=$1} END {print n+0}') failed=$(grep -oE '[0-9]+ failed' <<< "$out" | awk '{n+=$1} END {print n+0}') compile-errors=$(grep -c '^error' <<< "$out")" >> "$LOG"
printf '%s\n' "$out"; exit $code
