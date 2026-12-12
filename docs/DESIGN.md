# Design

## Goal

Compare a full context file against an edited version on a real coding task, judged by a verifier the agent cannot see, and make the comparison reproducible offline.

## Decisions already taken

- Paired tasks: both conditions run on the same task revision.
- The report separates two things. The stable result holds task revision, condition, recording identity and verifier outcome, and is the only thing hashed. The run record holds wall time and live spend and is never hashed, because two correct replays take different amounts of time.
- Matching a recording uses the meaningful request fields, including the link between a tool call and its result. On a mismatch, replay shows the first divergent turn and stops.

## Open decisions (owner)

1. Model access: a host-side controller, or a narrow proxy channel into the isolated container. Test the proxy channel before committing to it; an isolated container network has only loopback.
2. Primary comparison and multiple-comparison method, declared before any ranking of conditions.
3. Pilot spend ceiling, and how concurrent calls reserve budget before they start.

## Experiment contract

The first deliverable is `docs/contract.md`, one page: baseline and edited condition, hidden verifier, stable hash fields, model-access boundary, pilot spend ceiling. See task BB-1.

## First milestone

One task, two conditions, each recorded live, each replayed twice. Changing a meaningful instruction must make replay report a mismatch. Inspect the agent-visible filesystem for hidden checks. Expand the task set only after authoring time and live cost are measured.
