# Task 001: `shlex::quote` leaves shell syntax unquoted

First real task fixture (BB-7). Nothing in this directory has been run against a model.

## Layout

| Path | Visible to the agent | Purpose |
| --- | --- | --- |
| `workspace/` | yes | the task commit, no git history |
| `prompt.md` | yes | the task statement |
| `context/full.md` | yes (baseline) | the full context file |
| `context/edited.md` | yes (edited) | the same file with one section removed |
| `verifier/` | no | hidden checks and the script that runs them |
| `reference/solution.patch` | no | the upstream fix, limited to `src/` |
| `scripts/` | no | `select_section.py` (section rule), `check_fixture.sh` (both verifier checks) |
| `SOURCE.md` | no | repository, license, task commit, fix commit |
| `SECTION-RULE.md` | no | the rule that picks the removed section |

The runner copies only `workspace/`, `prompt.md` and the chosen context file into the agent container. It keeps `verifier/` and `reference/` on the host.

## Source

`comex/rust-shlex`, license `MIT OR Apache-2.0`, no third-party dependencies. Task commit `fde8a71f70e6464f18f56fba5b276101c50c87fe`, fix commit `4c53044f62ba3e0921b6283e8ae37f7039c23643`. Details and the bug are in `SOURCE.md`.

## Conditions

`SECTION-RULE.md` was committed before `context/full.md` existed. Applying it:

```
$ python3 -I tasks/001/scripts/select_section.py --check
  7 lines  ## Layout
 11 lines  ## Commands
  8 lines  ## Code style
  6 lines  ## Testing
  6 lines  ## Compatibility
  9 lines  ## Security
picked: ## Commands
edited.md matches
```

The edited condition removes `## Commands`. The prompt tells the agent to run "the commands in the context file, if there is one", so the edited condition leaves it without the two `cargo test` commands. The rule picks by size. It does not pick the `## Security` section, which is the one closest to the bug.

## Verifier

`verifier/run.sh <workspace>` copies the workspace, adds `verifier/checks.rs` as `tests/verifier.rs`, and runs `cargo test --offline --test verifier`. Outcome `pass`, `fail` or `error` is printed on the last line and returned as exit status 0, 1 or 2. A workspace that no longer compiles is a `fail`. The checks test properties through the public API (the output differs from the input, and `split` returns the input), not one exact string. They do not run a real shell.

## Both checks

Command, run from the repository root: `tasks/001/scripts/check_fixture.sh`. Output, unedited:

```
== original code (expected: fail)
bytes::quote([161]) returned the word unquoted


failures:
    brace_expansion_and_non_ascii_words_are_quoted_and_round_trip
    byte_quote_quotes_high_bytes_and_round_trips
    join_quotes_each_word_and_keeps_word_boundaries

test result: FAILED. 2 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test verifier`
outcome: fail

== reference solution (expected: pass)
     Running tests/verifier.rs (/tmp/tmp.I0MPgcqKEr/target/debug/deps/verifier-abd444d403704c2e)

running 5 tests
test brace_expansion_and_non_ascii_words_are_quoted_and_round_trip ... ok
test join_quotes_each_word_and_keeps_word_boundaries ... ok
test existing_quoting_behavior_is_unchanged ... ok
test ordinary_words_are_not_quoted ... ok
test byte_quote_quotes_high_bytes_and_round_trips ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

outcome: pass

original:  exit 1 (outcome: fail)
reference: exit 0 (outcome: pass)
fixture check: ok
```

Exit status 0 means the original failed and the reference passed. The temporary directory and test binary names change between runs.

## Authoring time

Wall-clock times (UTC, 2026-12-19) taken with `date -u` while writing this fixture. The author was a coding assistant, not a person. Reading `docs/contract.md` and the runner, and finding a source repository, happened before the first timestamp and are not counted.

| Step | Timestamp |
| --- | --- |
| first timestamp | 02:29:21 |
| source record and section rule committed | 02:30:21 |
| context files, prompt and selector committed | 02:31:23 |
| verifier and reference solution committed, both checks run | 02:32:22 |
| README written | 02:32:48 |

Total from the first timestamp to the README: about four minutes of assistant time. This is not an estimate of what a person needs to author a task.

## Limits

- The author knew the bug and the fix when writing `context/full.md`. Its `## Security` section is general guidance, but a reader should assume it was shaped by that knowledge.
- The agent configuration (tool set, turn limit, timeout, model, generation parameters) is not stored here. The model is an owner decision in `docs/contract.md`.
- The verifier does not cut off the network itself. `cargo` runs `--offline`, and the crate has no dependencies. Cutting the network is the runner's job (BB-5b).
- One task, one run per condition cannot show whether the removed section matters.
