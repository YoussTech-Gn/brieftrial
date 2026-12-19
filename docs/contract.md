# Experiment contract

This page fixes the rules of the first experiment so every component is built against the same definitions. A value marked pending must be filled in before the first live recording, and not before.

## Question

Does removing one section from a context file change whether an agent solves a real coding task?

## Conditions

- **baseline**: the full context file.
- **edited**: the same file with exactly one section removed. The section is chosen when the first task is authored (BB-7) and named in the task's fixture.

Both conditions run on the same task revision. Results are compared as pairs.

## Verifier

An executable check that lives outside the filesystem the agent can see. The host runs it after the agent finishes. Its outcome is pass or fail, plus the names of the failing checks. BB-5 tests that no verifier file is visible to the agent.

## Stable result

The stable result is the only thing hashed. Its fields:

1. task revision (commit of the task fixture)
2. condition (`baseline` or `edited`)
3. recording identity (content hash of the recording)
4. verifier outcome

Wall time, token counts, spend and timestamps go into a separate run record and are never hashed.

## Matching a recording

A request matches a recorded request when these fields are equal: model, context text, messages, tool definitions, tool-call arguments and the result linked to each call. Request IDs and timestamps are ignored. On a mismatch, replay stops at the first divergent turn and reports the field that differed.

## What a replay proves

Replaying one recording shows that the harness computes the same stable result from the same exchanges. It does not show that a model would answer the same way live. Each condition is recorded live; replaying that recording many times is still one observation.

## Model access

Default: a host-side controller. The agent runs in an isolated container and reaches the model only through the controller on the host. If the agent client must run inside the container, a narrow proxy channel is tested before it is adopted, because an isolated container network provides only loopback.

Development and tests use a scripted fake model server that returns fixed responses. It needs no network and costs nothing.

## Comparison and reporting

One primary comparison is declared in advance: pass rate of `edited` against `baseline` on the same tasks. The pilot report shows paired outcomes per task and states what it cannot conclude. No ranking of conditions is claimed until more conditions and a multiple-comparison method are chosen.

## Pending owner decisions

- Model used for live recording.
- Pilot spend ceiling, and how concurrent calls reserve budget before they start.

Live recording starts only after both are written here.
