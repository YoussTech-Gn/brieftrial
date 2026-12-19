# Tasks

Each task lists the paths it may touch and how it is accepted.

## BB-1 Experiment contract
Paths: `docs/contract.md`
Accepted when: the owner approves a one-page contract naming baseline and edited condition, hidden verifier, stable hash fields and model-access boundary. The model and pilot spend ceiling stay pending in the contract; live recording waits for them, and the other tasks do not.

## BB-2 Recording format and recorder
Paths: `crates/bb-record`
Accepted when: a recorded exchange round-trips through storage unchanged, and the stored request keeps the link between each tool call and its result.

## BB-3 Replay engine
Paths: `crates/bb-replay`
Accepted when: replay serves recorded responses in order, and a changed meaningful request field stops replay at that turn and reports the difference.

## BB-4 Stable result and run record
Paths: `crates/bb-report`
Accepted when: two replays of one recording produce byte-identical stable results while their run records differ in timing; no timing or spend field enters the hash.

## BB-5 Isolated task runner
Paths: `runner/`
Accepted when: a test lists the filesystem the agent can see and finds no verifier files. Uses the host-side controller from `docs/contract.md`.

## BB-6 Command line
Paths: `crates/bb-cli`
Accepted when: `run`, `replay` and `compare` work end to end on the BB-7 fixture.

## BB-7 First task fixture
Paths: `tasks/001/`
Accepted when: one real task has a full context file, one edited version and a hidden verifier, with authoring time logged.

## BB-8 Pilot report
Paths: `docs/pilot.md`
Accepted when: it shows paired task outcomes for both conditions, live cost, authoring time, and states what the pilot cannot conclude.
