# Harness check (BB-8a)

Written by the same assistant that wrote the command line; not an independent check.

No live recording was made. Every command below used the scripted fake model. Spend was zero.

The command list was committed before these commands were run, and before any file under `crates/bb-cli` was opened for this task. The fixture is `tasks/001/` on `main` at commit `831cd7a`. Output was written under a temporary directory that is not committed.

Each section separates what was verified by running, what was read in documentation, and what is assumed.

## Build

Verified by running, from the repository root:

```
cargo build -q -p bb-cli
```

Exit 0.

`target/debug/bb` with no arguments exited 1. Standard error was:

```
missing command: expected run, replay or compare
bb run --task <dir> --condition <baseline|edited|none> --out <dir> [--script <file>] [--task-revision <id>] [--model scripted]
bb replay --recording <file> --task <dir> --condition <baseline|edited|none> --out <dir> [--task-revision <id>]
bb compare <left-report.json> <right-report.json>
```

## Criterion 1

Read in `docs/contract.md`: replaying a recording twice gives byte-identical stable results.

Verified by running:

```
WORKDIR=$(mktemp -d)
target/debug/bb run --task tasks/001 --condition baseline --out "$WORKDIR/run"
```

Exit 0. Standard output:

```
scripted fake model: no live model call
recording: /tmp/tmp.PTXRAsCZrC/run/recording.json
outcome: pass
stable hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
```

A later capture of the same command showed that Cargo also writes a `Finished` line to standard error. That line is not part of the `bb` result.

```
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-a"
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-b"
```

Both exited 0. Each printed:

```
outcome: pass
stable hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
```

```
target/debug/bb compare "$WORKDIR/replay-a/report.json" "$WORKDIR/replay-b/report.json"
```

Exit 0. Printed:

```
left hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
right hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
stable results match: yes
```

The `stable` object in both replay reports was:

```
{"condition":"baseline","context_hash":"106138caf97c8031fa56f7dc39f8b857af613ea73228c400feaf68f932b24cd0","outcome":"pass","recording_id":"1ecb90b4d3d7805c3eb4da40051b6844cc8354c6f7ccd8ab3386bd731e27119e","task_revision":"50c0d25fec7aff18b4b595482d1e02a47e3bf4f9"}
```

The two `stable` objects were equal. The two `run` objects were not equal: `replay-a` recorded `wall_time_ms` 329, and `replay-b` recorded `wall_time_ms` 342.

This shows criterion 1 for one scripted recording of the baseline condition. It does not show that a live model would answer the same way.

A second `bb run` of the same fixture and condition, made later in the same check, printed stable hash `9b5390a244a1e5b7ff32acfad998fec19c3aebe49e24e65ed4986eb49255b8a3`. The two recordings were not byte-identical. Their `final_patch` text differed in the unified-diff timestamps, for example `2026-12-19 09:13:42.206718608 +0000` and `2026-12-19 09:13:57.434621116 +0000`. After those timestamp fields were removed, the two patches were equal. Criterion 1 asks for two replays of one recording, not for two separate runs to share a hash.

## Criterion 2

Read in `docs/contract.md`: changing a meaningful instruction makes replay stop at the first divergent turn and name the field that differed.

Verified by running, with the baseline recording from criterion 1:

```
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition edited --out "$WORKDIR/replay-edited"
```

Exit 1. Standard error:

```
replay stopped at turn 0: context differs (context)
```

No `report.json` was written under `replay-edited`.

This shows that replaying the baseline recording against the edited context file stops at turn 0 and names `context`. The contract's matching fields include context text. This check did not change any other listed field.

## Criterion 3

Read in `docs/contract.md`: the agent cannot see the verifier or the git history of the task.

**Not shown.** `bb run`, `bb replay` and `bb compare` do not print the filesystem the agent can see. This report does not open runner internals to fill that gap.

## Criterion 4

Read in `docs/contract.md`: the verifier fails on the original code and passes on the reference solution.

**Not shown.** `bb run` recorded one scripted agent run whose outcome was `pass`. That outcome is the verifier result of that run's patch. It is not a public check that the verifier fails on the original code and passes on the reference solution.

## What this check cannot conclude

A scripted fake model is not a live recording. Replaying one recording twice is still one observation. Criteria 3 and 4 remain for a check that can inspect isolation and the fixture verifier. BB-8 stays blocked on the owner's model and spending cap.
