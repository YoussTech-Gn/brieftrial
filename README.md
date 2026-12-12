# briefbench

Measures whether a context file (the instructions an agent reads before it works) changes how a coding agent performs on real tasks. Model exchanges are recorded once and replayed offline, so a comparison can be reproduced without new model spend.

Status: design. Nothing here has been run against a real model.

## What a replay proves

A replay proves that, given the same recorded exchanges, the harness computes the same stable result. It does not prove that the model would answer the same way live, and it does not measure the effect of an instruction that was not recorded. Each experimental condition is recorded live; replaying one recording many times is still one observation.

## Layout

| Path | Purpose |
| --- | --- |
| `crates/bb-record` | capture model exchanges |
| `crates/bb-replay` | serve a recording, stop at the first divergent turn |
| `crates/bb-report` | stable result (hashed) and run record (timing, spend) |
| `tasks/` | task fixtures with hidden checks (not yet created) |
| `docs/` | design, tasks, experiment contract |

## Build

```
cargo test --workspace
```
