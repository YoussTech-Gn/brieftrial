# Source of task 001

| Item | Value |
| --- | --- |
| Repository | https://github.com/comex/rust-shlex (crate `shlex`) |
| License | `MIT OR Apache-2.0` (from `Cargo.toml`; `LICENSE-MIT` and `LICENSE-APACHE` are kept in the snapshot) |
| Commit before the fix (task commit) | `fde8a71f70e6464f18f56fba5b276101c50c87fe` ("Version bump", crate version 1.2.0) |
| Fix commit | `4c53044f62ba3e0921b6283e8ae37f7039c23643` ("Minimal fix for the high-severity issue without bumping MSRV", crate version 1.2.1) |
| Advisory | GHSA-r7qv-8r2h-pg27 / RUSTSEC-2024-0006 |
| Third-party dependencies | none (`[dependencies]` is absent from `Cargo.toml`) |

## The bug

`shlex::quote` and `shlex::bytes::quote` left some characters unquoted that a shell treats specially. The fix commit adds `{` and `}` (brace expansion) and every byte from `0x80` up. Input such as `{foo,bar}` was returned unquoted, so a shell would expand it into two words.

## Regression test in the fix commit

The fix commit adds `assert_eq!(quote("{foo,bar}"), "\"{foo,bar}\"")` to `test_quote` in `src/lib.rs`, and changes the expected result for `INVALID_UTF8` in `src/bytes.rs` from the raw byte to the byte inside double quotes (`INVALID_UTF8_DOUBLEQUOTED`). The hidden verifier is built from these two behaviours.

## What the task commit contains

The snapshot in `workspace/` is `git archive` of the task commit: no `.git`, no later history. `fuzz/` is kept because it is part of the commit; it has its own manifest and is not built by `cargo test`.

## Not decided here

The agent configuration (tool set, turn limit, timeout, model, generation parameters) is not stored in this fixture. The contract says it is fixed for the whole experiment, and the model is still an owner decision.
