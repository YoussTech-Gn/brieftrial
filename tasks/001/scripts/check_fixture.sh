#!/bin/sh
# Runs the hidden verifier on the original code and on the reference solution, and prints both
# results. Exits 0 only when the original fails and the reference passes, as BB-7 requires.
#
#   scripts/check_fixture.sh
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d) || exit 2
trap 'rm -rf "$scratch"' EXIT

cp -R "$root/workspace" "$scratch/original"
cp -R "$root/workspace" "$scratch/reference"
if ! (cd "$scratch/reference" && patch -p1 --no-backup-if-mismatch -s <"$root/reference/solution.patch"); then
    echo "reference patch does not apply to the workspace" >&2
    exit 2
fi

echo "== original code (expected: fail)"
"$root/verifier/run.sh" "$scratch/original" >"$scratch/original.log" 2>&1
original=$?
tail -n 12 "$scratch/original.log"

echo
echo "== reference solution (expected: pass)"
"$root/verifier/run.sh" "$scratch/reference" >"$scratch/reference.log" 2>&1
reference=$?
tail -n 12 "$scratch/reference.log"

echo
echo "original:  exit $original ($(tail -n 1 "$scratch/original.log"))"
echo "reference: exit $reference ($(tail -n 1 "$scratch/reference.log"))"

if [ "$original" -eq 1 ] && [ "$reference" -eq 0 ]; then
    echo "fixture check: ok"
    exit 0
fi
echo "fixture check: FAILED" >&2
exit 1
