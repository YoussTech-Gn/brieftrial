# Experiment contract

These rules fix the first experiment so every component is built against the same definitions. The pending decisions at the end must be filled in before the first live recording, and not before.

## Purpose of the first experiment

The first experiment tests the harness, not the context file. One task, two conditions, each recorded live once. It succeeds when all of these hold:

1. Replaying a recording twice gives byte-identical stable results.
2. Changing a meaningful instruction makes replay stop at the first divergent turn and name the field that differed.
3. The agent cannot see the verifier or the git history of the task.
4. The verifier fails on the original code and passes on the reference solution.
5. Live spend stays under the ceiling.

Whether the removed section helps is a later question. One run per condition cannot answer it; see Comparison.

If criterion 2 fails, stop and fix the harness before spending on more runs.

## Conditions

- **baseline**: the full context file.
- **edited**: the same file with exactly one section removed.

The rule that picks the section is written before any run, and BB-7 records the rule and the section it picked. Both conditions use the same task revision and the same agent configuration. A third condition, **none** (no context file), is added when more than the first task runs, so the effect of the file itself can be measured.

## Agent configuration

Fixed for the whole experiment and identical across conditions: tool set, turn limit, wall-clock timeout, model and generation parameters. It is stored in the task fixture and in the run record.

## Task workspace and verifier

- The agent sees a snapshot of the repository at the task commit, without git history, so it cannot copy the real fix from later commits.
- The verifier lives outside the filesystem the agent can see. It belongs to the task fixture, so the task revision identifies it.
- A fixture is accepted only if its verifier fails on the original code and passes on the reference solution.
- When the agent finishes, the host copies the agent's changes out as a patch, applies it to a clean copy of the snapshot, and runs the verifier there with no network.

## Outcomes

- **pass** and **fail**: the verifier's result. Reaching the turn limit or the timeout is a fail, because it is agent behavior.
- **error**: the run itself broke (lost connection, container crash). It says nothing about the agent. Errors are reported with counts and left out of comparisons.

## Recording

A recording holds the model exchanges (requests, responses, and each tool call with the result linked to it), the model identifier and generation parameters, the agent configuration and the final patch.

Live recordings stay out of git; only their content hash is committed. Small scripted recordings used by tests are committed. Secrets are removed before a recording is stored.

## Stable result

Only the stable result is hashed, with SHA-256 over canonical JSON (sorted keys, UTF-8, no insignificant whitespace). Its fields:

1. task revision (commit of the task fixture, which includes the verifier)
2. condition and the content hash of its context file
3. recording identity (content hash of the recording)
4. outcome

Wall time, token counts, spend, timestamps and harness version go into the run record and are never hashed. A newer harness replaying an old recording must reproduce the old stable result, and a hash that included the harness version could not check that.

## Replay

Replay serves model responses and tool results from the recording. No tool runs live, so tool output cannot vary between replays. A request matches the recorded one when these fields are equal: model, generation parameters, context text, messages, tool definitions, tool-call arguments and the result linked to each call. Only request IDs and timestamps created by the harness are ignored.

On a mismatch, replay stops at the first divergent turn and names the field. Replay recomputes the outcome by running the verifier on the recorded patch, which works offline.

## What a replay proves

Replaying one recording shows that the harness computes the same stable result from the same exchanges. It does not show that a model would answer the same way live, because providers can change a model's behavior under the same name. Each condition is recorded live; replaying that recording many times is still one observation.

## Model access

Default: a host-side controller. The agent runs in an isolated container and reaches the model only through the controller on the host. If the agent client must run inside the container, a narrow proxy channel is tested before it is adopted, because an isolated container network provides only loopback.

Development and tests use a scripted fake model server that returns fixed responses. It needs no network and costs nothing.

## Comparison

- Each condition is recorded live k times on each of N tasks. N and k are fixed before running. Each run is one recording.
- Reports show paired outcomes per task and the counts of pass, fail and error.
- One primary comparison is declared in advance: pass rate of edited against baseline on the same tasks. No ranking among more conditions is claimed until a multiple-comparison method is chosen.
- The first experiment draws no conclusion about the context file.

## Pending owner decisions

- Model used for live recording.
- Pilot spend ceiling, and how concurrent calls reserve budget before they start.
- N and k for the first comparison after the harness test.

Live recording starts only after the model and the spend ceiling are written here.

## First fixture

`tasks/001/`, accepted into `main` with BB-7: `comex/rust-shlex`, license `MIT OR Apache-2.0`, task commit `fde8a71f70e6464f18f56fba5b276101c50c87fe`. `tasks/001/SOURCE.md` has the details. The owner can still replace it before the first live recording.
