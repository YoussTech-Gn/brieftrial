#!/usr/bin/env bash
# Runs the scripted harness check from docs/harness-check.md through the public
# command line, so a change that makes runs or replays drift fails CI instead of
# being found by hand. Needs Docker, the x86_64-unknown-linux-musl target and a
# musl linker, like `brieftrial run` itself. Makes no live model call.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --quiet -p brieftrial-cli
brieftrial=target/debug/brieftrial
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
  echo "harness check failed: $*" >&2
  for log in "$work"/*.txt; do
    [ -e "$log" ] || continue
    echo "--- $(basename "$log")" >&2
    cat "$log" >&2
  done
  exit 1
}

hash_of() {
  sed -n 's/^stable hash: //p' "$1"
}

# Two separate runs of the same fixture and condition must record the same
# bytes: the timestamps of the diff headers once leaked into the recording.
"$brieftrial" run --task tasks/001 --condition baseline --out "$work/run-a" >"$work/run-a.txt" 2>&1 ||
  fail "first scripted run exited non-zero"
"$brieftrial" run --task tasks/001 --condition baseline --out "$work/run-b" >"$work/run-b.txt" 2>&1 ||
  fail "second scripted run exited non-zero"
grep -qx 'outcome: pass' "$work/run-a.txt" || fail "scripted baseline run did not pass"
cmp -s "$work/run-a/recording.json" "$work/run-b/recording.json" ||
  fail "two runs of one fixture recorded different bytes"
run_hash=$(hash_of "$work/run-a.txt")
[ -n "$run_hash" ] || fail "run printed no stable hash"
[ "$run_hash" = "$(hash_of "$work/run-b.txt")" ] || fail "two runs printed different hashes"

# Criterion 1: two replays of one recording give the same stable result.
for name in replay-a replay-b; do
  "$brieftrial" replay --recording "$work/run-a/recording.json" --task tasks/001 \
    --condition baseline --out "$work/$name" >"$work/$name.txt"
  [ "$(hash_of "$work/$name.txt")" = "$run_hash" ] || fail "$name hash differs from the run"
done
"$brieftrial" compare "$work/replay-a/report.json" "$work/replay-b/report.json" >"$work/compare.txt"
grep -qx 'stable results match: yes' "$work/compare.txt" || fail "compare did not report a match"

# Criterion 2: a changed context stops replay at the first turn and names it.
if "$brieftrial" replay --recording "$work/run-a/recording.json" --task tasks/001 \
  --condition edited --out "$work/replay-edited" >"$work/edited.txt" 2>&1; then
  fail "replay against the edited context did not stop"
fi
grep -q 'replay stopped at turn 0: context differs (context)' "$work/edited.txt" ||
  fail "replay against the edited context did not name the field"

# The command line never calls a live model.
if "$brieftrial" run --task tasks/001 --condition baseline --out "$work/live" --model live \
  >"$work/live.txt" 2>&1; then
  fail "a live model name was accepted"
fi
grep -q 'model live is refused' "$work/live.txt" || fail "live model refusal text changed"

# Criterion 4: the verifier fails on the original code and passes on the
# reference solution.
tasks/001/scripts/check_fixture.sh

echo "harness check: ok (stable hash $run_hash)"
