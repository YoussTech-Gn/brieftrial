# briefbench

Measures whether a context file (the instructions an agent reads before it works) changes how a coding agent performs on real tasks. Model exchanges are recorded once and replayed offline, so a comparison can be reproduced without new model spend.

No live recording exists. Every run recorded in this repository used the scripted fake model. BB-8 stays blocked on the owner's model and spending cap.

## What a replay proves

A replay proves that, given the same recorded exchanges, the harness computes the same stable result. It does not prove that the model would answer the same way live, and it does not measure the effect of an instruction that was not recorded. Each experimental condition is recorded live; replaying one recording many times is still one observation.

## What exists

| Path | Purpose |
| --- | --- |
| `crates/bb-record` | capture model exchanges, generation parameters, agent configuration and the final patch |
| `crates/bb-replay` | serve a recording, stop at the first divergent turn and name the field |
| `crates/bb-report` | stable result (hashed) and run record (timing, spend) |
| `crates/bb-cli` | the `bb` command line: `run`, `replay` and `compare` |
| `runner/` | isolated task container, host-side model controller, patch and clean verification |
| `tasks/001/` | first task fixture, with a hidden verifier and a reference solution |
| `docs/contract.md` | experiment contract |
| `docs/harness-check.md` | BB-8a scripted check of the public command line |
| `docs/DESIGN.md` | design and the open owner decisions |
| `docs/TASKS.md` | task list |

`bb run` uses the scripted fake model. A live model name is refused. The default script is `crates/bb-cli/scripts/001.json`. Without `--task-revision`, the task revision is the last commit that touched the task directory.

`runner/` is its own Cargo workspace. The command line builds the agent binary for `x86_64-unknown-linux-musl` and runs the task in Docker with image `alpine:3.21`.

## How to run it

The workspace `Cargo.toml` declares `rust-version = "1.85"`. See Verification for the toolchain that ran the commands below. `bb run` needs Docker, the `x86_64-unknown-linux-musl` target, and a musl linker.

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo fmt --manifest-path runner/Cargo.toml --all --check
cargo clippy --manifest-path runner/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path runner/Cargo.toml
```

Build the command line, then show its usage:

```
cargo build -p bb-cli
target/debug/bb
```

`target/debug/bb` with no arguments exits 1 and prints the usage for `run`, `replay` and `compare`.

A scripted baseline run of the first fixture, two replays of that recording, and a comparison:

```
WORKDIR=$(mktemp -d)
target/debug/bb run --task tasks/001 --condition baseline --out "$WORKDIR/run"
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-a"
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/replay-b"
target/debug/bb compare "$WORKDIR/replay-a/report.json" "$WORKDIR/replay-b/report.json"
```

The run printed `scripted fake model: no live model call` and `outcome: pass`. Both replays printed the same stable hash as the run. `compare` printed `stable results match: yes` and exited 0. Cargo also writes a `Finished` line to standard error during `bb run`. That line is not part of the `bb` result.

Replaying the baseline recording against the edited context file:

```
target/debug/bb replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition edited --out "$WORKDIR/replay-edited"
```

This exited 1 and printed `replay stopped at turn 0: context differs (context)`.

A live model name is refused:

```
target/debug/bb run --task tasks/001 --condition baseline --out "$WORKDIR/live" --model live
```

This exited 1 and printed `model live is refused: run uses the scripted fake model and makes no live model call`.

`scripts/harness-check.sh` runs all of the above, plus a second `bb run` whose recording must be byte-identical to the first, and fails on any difference. CI runs it in the `harness` job.

The fixture's own check that the verifier fails on the original code and passes on the reference solution:

```
tasks/001/scripts/check_fixture.sh
```

This exited 0 and printed `fixture check: ok`.

## Open limits

- No live recording exists. BB-8 is blocked on the owner's model and spending cap. `docs/contract.md` and `docs/DESIGN.md` still list those two decisions as pending, with N and k. The first fixture is recorded there as `tasks/001/`.
- `docs/harness-check.md` shows contract criteria 1, 2 and 4 through the public command line. Criterion 3 is shown in part: the agent's tools see no `.git`, `verifier/` or `reference/`. Container-wide isolation is covered only by runner tests on synthetic fixtures.
- `bb run` records `turn_limit` 0 and `wall_clock_timeout_ms` 0. The contract says those values are fixed for the experiment. They are not stored in the fixture.
- `bb compare` exits 0 when the two stable hashes differ. It prints `stable results match: no`.
- Live recordings stay out of git. `.gitignore` lists `/recordings/live/`.
- One task and a scripted fake model cannot show whether the removed context section matters.

## Verification

Verified by running, on 19 December 2026, from this repository, with `rustc 1.100.1`, `cargo 1.100.1`, Docker 29.1.3, and the `x86_64-unknown-linux-musl` target installed:

- `cargo fmt --all --check` exited 0.
- `cargo clippy --workspace --all-targets -- -D warnings` exited 0.
- `cargo test --workspace` exited 0. `bb-cli` ran 6 tests. `bb-record` ran 9 tests. `bb-replay` ran 11 generation-parameter tests and 17 replay tests. `bb-report` ran 13 tests.
- The three runner commands above each exited 0. Runner tests included the isolation test, the no-git-history test, the clean no-network verifier test, and the test that the same change gives the same patch at different times.
- `cargo build -p bb-cli` exited 0.
- `target/debug/bb` with no arguments exited 1 and printed the usage text above.
- Two `bb run` commands of `tasks/001` with condition `baseline`, one second apart, both exited 0 with outcome `pass` and stable hash `6b03c3549a0939137061d76119edd49b13f2f52d7e23a64267759302d6247e55`. The two `recording.json` files were byte-identical.
- Two `bb replay` commands of the first recording both exited 0 with that same hash. `bb compare` of the two replay reports printed `stable results match: yes` and exited 0. The two `stable` objects were equal. The two `run` objects differed in timing.
- `bb replay` of that recording against condition `edited` exited 1 with `replay stopped at turn 0: context differs (context)`.
- `bb run` with `--model live` exited 1 with the refusal text above.
- `bb run` with condition `none` exited 0 and outcome `pass`.
- `bb compare` of the baseline replay report and the edited run report exited 0 and printed `stable results match: no`.
- `tasks/001/scripts/check_fixture.sh` exited 0. The original code failed the verifier and the reference solution passed it.

Read in the repository: the crate list, `crates/bb-cli/src/main.rs`, `crates/bb-cli/src/text.rs`, `runner/src/lib.rs`, `runner/src/container.rs`, `docs/contract.md`, `docs/DESIGN.md`, `docs/TASKS.md`, `docs/harness-check.md`, `tasks/001/README.md`, and `.github/workflows/ci.yml`.

Assumed: nothing outside this repository. No live model call was made.

## License

Copyright 2026 YoussTech-Gn.

Licensed under the Apache License, Version 2.0 ([LICENSE](LICENSE) or <https://www.apache.org/licenses/LICENSE-2.0>).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work, as defined in the Apache-2.0 license, shall be licensed as above, without any additional terms or conditions.
