#!/bin/sh
# Runs the hidden checks against a workspace directory.
#
#   run.sh <workspace-dir>
#
# The workspace is copied first, so the checks are never added to the directory that was
# passed in. The last line printed is `outcome: pass`, `outcome: fail` or `outcome: error`,
# and the exit status is 0, 1 or 2 to match.
#
#   pass   the hidden checks compile and succeed
#   fail   the checks fail, or the workspace no longer compiles (agent behavior)
#   error  the verifier itself could not run (missing directory, no cargo)
#
# The crate has no dependencies, so `--offline` is enough. Cutting off the network for the
# whole process is the runner's job (BB-5b), not this script's.
set -u

here=$(cd "$(dirname "$0")" && pwd)
workspace=${1:-}

if [ -z "$workspace" ] || [ ! -f "$workspace/Cargo.toml" ]; then
    echo "verifier: '$workspace' is not a crate directory" >&2
    echo "outcome: error"
    exit 2
fi
if ! command -v cargo >/dev/null 2>&1; then
    echo "verifier: cargo not found" >&2
    echo "outcome: error"
    exit 2
fi

scratch=$(mktemp -d) || { echo "outcome: error"; exit 2; }
trap 'rm -rf "$scratch"' EXIT

cp -R "$workspace" "$scratch/crate" || { echo "outcome: error"; exit 2; }
rm -rf "$scratch/crate/target"
mkdir -p "$scratch/crate/tests"
cp "$here/checks.rs" "$scratch/crate/tests/verifier.rs"

(
    cd "$scratch/crate" &&
    CARGO_TARGET_DIR="$scratch/target" CARGO_NET_OFFLINE=true \
        cargo test --offline --test verifier
)
status=$?

# Cargo exits 101 for a failed test and for a compile error. Both are the agent's result.
case $status in
    0) echo "outcome: pass"; exit 0 ;;
    101) echo "outcome: fail"; exit 1 ;;
    *) echo "outcome: error"; exit 2 ;;
esac
