# Harness check (BB-8a)

Written by the same assistant that wrote the command line; not an independent check.

Command, crate, and path names below use the current project name. The runs themselves were made before that rename.

No live recording was made. Every command below used the scripted fake model. Spend was zero.

The command list was committed before these commands were run, and before any file under `crates/brieftrial-cli` was opened for this task. The fixture is `tasks/001/` on `main` at commit `831cd7a`. Output was written under a temporary directory that is not committed. The stable hashes quoted below come from that commit. A later runner fix changed the recorded patch, so a run on current `main` prints a different hash; see the end of Criterion 1.

Each section separates what was verified by running, what was read in documentation, and what is assumed.

## Build

Verified by running, from the repository root:

```
cargo build -q -p brieftrial-cli
```

Exit 0.

`target/debug/brieftrial` with no arguments exited 1. Standard error was:

```
missing command: expected run, replay or compare
brieftrial run --task <dir> --condition <baseline|edited|none> --out <dir> [--script <file>] [--task-revision <id>] [--model scripted]
brieftrial replay --recording <file> --task <dir> --condition <baseline|edited|none> --out <dir> [--task-revision <id>]
brieftrial compare <left-report.json> <right-report.json>
```

## Criterion 1

Read in `docs/contract.md`: replaying a recording twice gives byte-identical stable results.

Verified by running:

```
WORKDIR=$(mktemp -d)
target/debug/brieftrial run --task tasks/001 --condition baseline --out "$WORKDIR/run"
```

Exit 0. Standard output:

```
scripted fake model: no live model call
recording: /tmp/tmp.PTXRAsCZrC/run/recording.json
outcome: pass
stable hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
```

A later capture of the same command showed that Cargo also writes a `Finished` line to standard error. That line is not part of the `brieftrial` result.

```
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-a"
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-b"
```

Both exited 0. Each printed:

```
outcome: pass
stable hash: 730f7603cb3fae023f0cd4c2a930d5aa57a59f9500072bacbf93982a421d086c
```

```
target/debug/brieftrial compare "$WORKDIR/replay-a/report.json" "$WORKDIR/replay-b/report.json"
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

A second `brieftrial run` of the same fixture and condition, made later in the same check, printed stable hash `9b5390a244a1e5b7ff32acfad998fec19c3aebe49e24e65ed4986eb49255b8a3`. The two recordings were not byte-identical. Their `final_patch` text differed in the unified-diff timestamps, for example `2026-12-19 09:13:42.206718608 +0000` and `2026-12-19 09:13:57.434621116 +0000`. After those timestamp fields were removed, the two patches were equal. Criterion 1 asks for two replays of one recording, not for two separate runs to share a hash.

That difference is a harness defect, not noise to accept. The contract keeps timestamps out of the stable result, but the patch timestamps reach it through the recording identity: `runner/src/verify.rs` runs `diff -ruN`, which prints file modification times, and the patch is part of the recording that is hashed. The review confirmed it on `main` at `831cd7a`: two runs of a script that changes nothing (empty patch) gave the same stable hash, `fbd4de78…`, while the default script gave a different hash on every run. The fix is a separate change to the runner, outside this report's paths, merged as `f9dc2e5` ("fix(runner): give the same change the same patch on every run").

Re-checked after that fix, on `main` at `6275fab`: two `brieftrial run` commands of `tasks/001` with condition `baseline`, one second apart, both printed `outcome: pass` and stable hash `6b03c3549a0939137061d76119edd49b13f2f52d7e23a64267759302d6247e55`, and `cmp` found the two `recording.json` files byte-identical. The hashes quoted earlier in this section were produced before the fix and no longer match a run on `main`.

## Criterion 2

Read in `docs/contract.md`: changing a meaningful instruction makes replay stop at the first divergent turn and name the field that differed.

Verified by running, with the baseline recording from criterion 1:

```
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition edited --out "$WORKDIR/replay-edited"
```

Exit 1. Standard error:

```
replay stopped at turn 0: context differs (context)
```

No `report.json` was written under `replay-edited`.

This shows that replaying the baseline recording against the edited context file stops at turn 0 and names `context`. The contract's matching fields include context text. This check did not change any other listed field.

## Criteria 3 and 4: added in review

The sections below were added by a different assistant reviewing this report, not by the author of the command line. The author had marked both criteria "not shown". Criterion 4 can be shown with the public command line, because `brieftrial run` accepts `--script`. Criterion 3 can be shown only in part.

Verified by running, on `main` at `831cd7a`, with Docker and the `x86_64-unknown-linux-musl` target installed (`brieftrial run` builds the agent for that target and starts it in an `alpine:3.21` container; without either, `brieftrial run` exits 1). Two scripts were written for the check and are not committed:

```
S=$(mktemp -d)
cat > "$S/no-change.json" <<'JSON'
[{"content": "No change.", "tool_calls": []}]
JSON
cat > "$S/list-files.json" <<'JSON'
[{"content": null, "tool_calls": [{"id": "call-list", "name": "list_files", "arguments": {}}]},
 {"content": "Listed.", "tool_calls": []}]
JSON
```

## Criterion 3

Read in `docs/contract.md`: the agent cannot see the verifier or the git history of the task.

```
target/debug/brieftrial run --task tasks/001 --condition baseline --script "$S/list-files.json" --out "$WORKDIR/list"
```

Exit 0, outcome `fail` (the script changes nothing). The recording holds the result of the agent's `list_files` call:

```
/work/.github/workflows/test.yml
/work/.gitignore
/work/CHANGELOG.md
/work/Cargo.toml
/work/LICENSE-APACHE
/work/LICENSE-MIT
/work/README.md
/work/context.txt
/work/fuzz/Cargo.toml
/work/fuzz/fuzz_targets/fuzz_next.rs
/work/fuzz/fuzz_targets/fuzz_quote.rs
/work/model.txt
/work/prompt.txt
/work/src/bytes.rs
/work/src/lib.rs
```

No `.git`, no `verifier/` and no `reference/` appear in the workspace the agent's tools can reach.

**Shown in part.** This is what the agent's tools see, not the whole container filesystem: the tools refuse paths outside `/work`. Read in the repository, not run through the command line: `runner/tests/isolation.rs` and `runner/tests/clean_verify.rs` list the container's visible paths (`/work`, `/agent`, `/run/brieftrial`) and check that no verifier file and no git history are among them. Those tests use small synthetic fixtures, not `tasks/001/`. They passed in the review run (`cargo test` in `runner/`).

## Criterion 4

Read in `docs/contract.md`: the verifier fails on the original code and passes on the reference solution.

Original code: a script that changes nothing, so the verifier runs on the unchanged snapshot.

```
target/debug/brieftrial run --task tasks/001 --condition baseline --script "$S/no-change.json" --out "$WORKDIR/no-change"
```

Exit 0. Standard output:

```
scripted fake model: no live model call
recording: <WORKDIR>/no-change/recording.json
outcome: fail
stable hash: fbd4de78147bfe98566a7afd9a2a5180a93bec0779e098cdf2ecfda6e2100eb1
```

The recording's `final_patch` was empty.

Reference solution: the default script, `crates/brieftrial-cli/scripts/001.json`, writes `src/lib.rs` and `src/bytes.rs`. The review compared both files with `tasks/001/workspace` after `patch -p1` with `tasks/001/reference/solution.patch`; both were byte-identical. So the default run is the reference solution.

```
target/debug/brieftrial run --task tasks/001 --condition baseline --out "$WORKDIR/reference"
```

Exit 0, `outcome: pass`.

**Shown** on this fixture, through the public command line. `tasks/001/scripts/check_fixture.sh` runs the same two checks without the harness; it is described in `tasks/001/README.md`.

## What this check cannot conclude

A scripted fake model is not a live recording. Replaying one recording twice is still one observation. Criterion 3 is shown for the agent's tools on this fixture and for the container only by synthetic repository tests. The author of this report also wrote the command line and BB-5b (`runner/tests/clean_verify.rs`, the git-history check). The reviewer wrote neither, but added only the two sections above, so the report as a whole is still not an independent check. BB-8 stays blocked on the owner's model and spending cap.
