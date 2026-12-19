# Tasks

Each task lists the paths it may touch and how it is accepted.

## BB-1 Experiment contract
Paths: `docs/contract.md`
Accepted when: the owner approves a one-page contract naming baseline and edited condition, hidden verifier, stable hash fields and model-access boundary. The model and pilot spend ceiling stay pending in the contract; live recording waits for them, and the other tasks do not.

## BB-1b Record the first fixture in the contract
Paths: `docs/contract.md`, `docs/DESIGN.md`, `README.md`
Accepted when: the contract and design no longer list the first fixture's source as pending, name `tasks/001/` with its repository, license and task commit, and leave the model, spend ceiling, N and k pending.

## BB-2 Recording format and recorder
Paths: `crates/brieftrial-record`
Accepted when: a recorded exchange round-trips through storage unchanged, and the stored request keeps the link between each tool call and its result.

## BB-2b Generation parameters and agent configuration in the recording
Paths: `crates/brieftrial-record`
Accepted when: a recording stores the model identifier, generation parameters, agent configuration and final patch, and loads back equal.

## BB-3 Replay engine
Paths: `crates/brieftrial-replay`
Accepted when: replay serves recorded model responses and tool results, nothing runs live, and a changed request field listed in `docs/contract.md` stops replay at that turn and names the field. Request IDs and timestamps created by the harness do not cause a mismatch.

## BB-3b Match generation parameters
Paths: `crates/brieftrial-replay`
Accepted when: a changed generation parameter in a request stops replay at that turn and names the field, using the parameters BB-2b records.

## BB-4 Stable result and run record
Paths: `crates/brieftrial-report`
Accepted when: two replays of one recording produce byte-identical stable results while their run records differ in timing; the hash is SHA-256 over canonical JSON of the fields in `docs/contract.md`; no timing, spend or harness-version field enters it. Outcome is one of pass, fail, error.

## BB-5 Isolated task runner
Paths: `runner/`
Accepted when: a test lists the filesystem the agent can see and finds no verifier files. Uses the host-side controller from `docs/contract.md`.

## BB-5b Snapshot without history, patch and clean verification
Paths: `runner/`
Accepted when: a test finds no git history in the agent-visible workspace. After the run the runner copies the agent's changes out as a patch, applies it to a clean snapshot and runs the verifier there with no network.

## BB-5c Run the runner tests in CI
Paths: `.github/workflows/ci.yml`, `Cargo.toml`
Accepted when: the CI job runs fmt, clippy and tests for `runner/`, and its log shows the isolation test ran.

## BB-5d Run the scripted harness check in CI
Paths: `.github/workflows/ci.yml`, `scripts/harness-check.sh`, `README.md`
Accepted when: CI runs the fixture through `brieftrial run` twice, finds byte-identical recordings and one hash, replays twice with a match, sees replay stop on the edited context, sees a live model refused and runs the fixture check; reverting the patch-header fix makes it fail.

## BB-6 Command line
Paths: `crates/brieftrial-cli`
Accepted when: `run`, `replay` and `compare` work end to end on the BB-7 fixture.

## BB-7 First task fixture
Paths: `tasks/001/`
Accepted when: one real task has a full context file, one edited version and a hidden verifier, with authoring time logged. The rule that picked the removed section is written down before any run. The verifier fails on the original code and passes on the reference solution, and both checks are recorded.

## BB-8 Pilot report
Paths: `docs/pilot.md`
Accepted when: it shows paired task outcomes for both conditions, live cost, authoring time, and states what the pilot cannot conclude.

## BB-8a Harness check report
Paths: `docs/harness-check.md`
Accepted when: it shows criteria 1 to 4 of `docs/contract.md` on the BB-7 fixture with a scripted fake model, with the commands and their output, and states that no live recording was made.

## DOC-1 README reflects what exists
Paths: `README.md`
Accepted when: every command in it was run and works, every claim matches merged code, and open limits are listed.

## BB-8b Harness check after the patch fix
Paths: `docs/harness-check.md`
Accepted when: the report says the timestamp defect is fixed on `main`, names the fixing commit, and shows two runs on `main` giving byte-identical recordings and the same hash.
