# BriefTrial

**Does the instruction file you give a coding agent actually help? BriefTrial measures it, and anyone can replay the result offline for free.**

## Why it exists

Teams write files like `AGENTS.md` to guide coding agents, then edit them on gut feeling. Nobody can show whether a section helps, and live model runs are too costly to repeat for every check. BriefTrial turns that guess into a test you can rerun.

## What it does

1. **Runs a real task.** A scripted stand-in for an agent fixes a real bug in an isolated container; a live model is not wired in yet. A hidden checker decides pass or fail. The agent never sees the checker, the reference fix, or the git history.
2. **Changes one thing.** The same task runs with the full instruction file, with one section removed, or with no file.
3. **Records once, replays forever.** Every exchange with the model is saved. A replay gives the same result byte for byte, with no new model spend.
4. **Catches drift.** If anything meaningful differs from the recording, replay stops at the first turn that changed and names it.

## Quick start

You need Rust 1.85 or newer, Docker, the `x86_64-unknown-linux-musl` target and a musl linker (`musl-tools` on Debian or Ubuntu). Commands below run on Linux.

```sh
rustup target add x86_64-unknown-linux-musl
cargo build -p brieftrial-cli
```

Run the first task, replay it twice, and compare:

```sh
WORKDIR=$(mktemp -d)
target/debug/brieftrial run --task tasks/001 --condition baseline --out "$WORKDIR/run"
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/a"
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition baseline --out "$WORKDIR/b"
target/debug/brieftrial compare "$WORKDIR/a/report.json" "$WORKDIR/b/report.json"
```

You should see `outcome: pass`, the same `stable hash` three times, and `stable results match: yes`.

Now replay that recording with one section of the instruction file removed:

```sh
target/debug/brieftrial replay --recording "$WORKDIR/run/recording.json" --task tasks/001 --condition edited --out "$WORKDIR/edited"
```

It stops with `replay stopped at turn 0: context differs (context)`. The harness noticed the change.

Run `target/debug/brieftrial` with no arguments to see every option.

## Status

Early. The harness works end to end. The experiment itself has not started.

**Works today**

- Run, replay and compare from the command line.
- Two runs of the same task give byte-identical recordings.
- The first real task, `tasks/001/`, comes from the `comex/rust-shlex` crate. Its checker fails on the original code and passes on the upstream fix.
- The agent's tools cannot see `.git`, the checker, or the reference fix.

**Not yet**

- No live model has been run. Every run so far uses a scripted fake model, and `brieftrial run` refuses a live model name. The model and spending cap are still open decisions.
- There is one task. One task cannot show whether an instruction section matters.
- The turn limit and time limit are recorded as `0` and are not yet stored in the task.
- `brieftrial compare` prints `stable results match: no` when results differ, but still exits `0`.

## How it is tested

Every change runs in CI:

- formatting, lint (`clippy -D warnings`) and unit tests for the main workspace and for `runner/`;
- an end-to-end check, `scripts/harness-check.sh`, that runs the task twice, replays it, and fails on any byte of difference;
- runner tests for isolation, no git history, and a checker that runs with no network.

Run the same checks locally:

```sh
cargo test --workspace
cargo test --manifest-path runner/Cargo.toml
scripts/harness-check.sh
tasks/001/scripts/check_fixture.sh
```

## Project layout

```text
crates/brieftrial-cli      the brieftrial command: run, replay, compare
crates/brieftrial-record   saves model exchanges, settings and the final patch
crates/brieftrial-replay   serves a recording and reports the first difference
crates/brieftrial-report   the stable result (hashed) and the run record (time, spend)
runner/            isolated task container and clean verification
tasks/001/         first task, with hidden checker and reference fix
docs/              experiment contract, design, harness check, task list
```

Start with [docs/contract.md](docs/contract.md) for the rules of the experiment and [docs/harness-check.md](docs/harness-check.md) for the full end-to-end check.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Open work is listed in [docs/TASKS.md](docs/TASKS.md).

## License

Copyright 2026 YoussTech-Gn.

Licensed under the Apache License, Version 2.0 ([LICENSE](LICENSE) or <https://www.apache.org/licenses/LICENSE-2.0>).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work, as defined in the Apache-2.0 license, shall be licensed as above, without any additional terms or conditions.
