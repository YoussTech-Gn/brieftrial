# Harness check (BB-8a)

Written by the same assistant that wrote the command line; not an independent check.

This list was written before any file under `crates/bb-cli` was opened for this task, and before any command below was run. Each criterion is copied from `docs/contract.md`. The commands use only the public command line: `bb run`, `bb replay` and `bb compare`. Where a criterion cannot be shown through that command line, the report will say "not shown".

No live recording is part of this check. The model is the scripted fake model. Spend stays zero.

The fixture is `tasks/001/`. Output directories are created under a temporary directory that is not committed.

Build the public command line once, from the repository root:

```
cargo build -q -p bb-cli
```

`BB` below means `target/debug/bb`.

## Criterion 1

Replaying a recording twice gives byte-identical stable results.

```
WORKDIR=$(mktemp -d)
$BB run --task tasks/001 --condition baseline --out "$WORKDIR/run"
$BB replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-a"
$BB replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-b"
$BB compare "$WORKDIR/replay-a/report.json" "$WORKDIR/replay-b/report.json"
```

The two replay reports are also compared as files for the stable object only, because `compare` is the public check and the report files are the public output of `replay`.

## Criterion 2

Changing a meaningful instruction makes replay stop at the first divergent turn and name the field that differed.

```
$BB replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition edited --out "$WORKDIR/replay-edited"
```

The baseline recording from criterion 1 is replayed against the edited condition. The edited context file is the meaningful instruction change on this fixture.

## Criterion 3

The agent cannot see the verifier or the git history of the task.

No command is listed. `bb run`, `bb replay` and `bb compare` do not print the filesystem the agent can see. This criterion is expected to be **not shown**.

## Criterion 4

The verifier fails on the original code and passes on the reference solution.

No command is listed. `bb run` records one scripted agent run. It does not run the verifier on the original code and on the reference solution as two separate public checks. This criterion is expected to be **not shown**.
