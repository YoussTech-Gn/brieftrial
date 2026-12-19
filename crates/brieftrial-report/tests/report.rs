//! Written from docs/contract.md (Stable result) and task BB-4.

use brieftrial_report::{
    Condition, Error, Outcome, Report, RunRecord, StableResult, content_hash, is_content_hash,
};

const CONTEXT: &[u8] = b"# Rules\n\nRun the tests before you finish.\n";
const RECORDING: &[u8] = b"{\"format\":\"brieftrial-recording\"}";

fn stable_with_context(context: &[u8]) -> StableResult {
    StableResult::new(
        "task-rev-0001",
        Condition::Baseline,
        content_hash(context),
        content_hash(RECORDING),
        Outcome::Pass,
    )
    .expect("valid")
}

fn run(version: &str, wall: u64) -> RunRecord {
    RunRecord {
        wall_time_ms: wall,
        input_tokens: 1200,
        output_tokens: 340,
        spend_micro_usd: 25_000,
        started_at: format!("2031-01-01T00:00:{wall:02}Z"),
        finished_at: format!("2031-01-01T00:01:{wall:02}Z"),
        harness_version: version.to_owned(),
    }
}

fn report(version: &str, wall: u64) -> Report {
    Report {
        stable: stable_with_context(CONTEXT),
        run: run(version, wall),
    }
}

#[test]
fn content_hash_matches_published_sha256_vectors() {
    assert_eq!(
        content_hash(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        content_hash(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn canonical_json_has_sorted_keys_and_no_whitespace() {
    let stable = StableResult::new(
        "task-rev-0001",
        Condition::Edited,
        content_hash(b"a"),
        content_hash(b"b"),
        Outcome::Fail,
    )
    .unwrap();
    let expected = format!(
        "{{\"condition\":\"edited\",\"context_hash\":\"{}\",\"outcome\":\"fail\",\"recording_id\":\"{}\",\"task_revision\":\"task-rev-0001\"}}",
        content_hash(b"a"),
        content_hash(b"b")
    );
    assert_eq!(
        String::from_utf8(stable.canonical_json()).unwrap(),
        expected
    );
}

#[test]
fn hash_is_sha256_of_the_canonical_bytes() {
    // Fixed input, so the expected digest was computed once outside this crate
    // with `printf %s '<canonical json>' | sha256sum`.
    let stable = StableResult::new(
        "r1",
        Condition::Baseline,
        "0".repeat(64),
        "f".repeat(64),
        Outcome::Pass,
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(stable.canonical_json()).unwrap(),
        format!(
            "{{\"condition\":\"baseline\",\"context_hash\":\"{}\",\"outcome\":\"pass\",\"recording_id\":\"{}\",\"task_revision\":\"r1\"}}",
            "0".repeat(64),
            "f".repeat(64)
        )
    );
    assert_eq!(stable.hash(), GOLDEN_HASH);
}

const GOLDEN_HASH: &str = "c256b879339fc3fa29ba6acc5638013622c70d49edbab6e809b327a09c954637";

#[test]
fn non_ascii_revision_is_written_as_utf8_not_escaped() {
    let stable = StableResult::new(
        "révision",
        Condition::None,
        "0".repeat(64),
        "0".repeat(64),
        Outcome::Error,
    )
    .unwrap();
    let json = String::from_utf8(stable.canonical_json()).unwrap();
    assert!(json.contains("\"révision\""), "{json}");
}

#[test]
fn two_replays_of_one_recording_give_identical_stable_bytes_and_different_run_records() {
    let first = report("0.1.0", 7);
    let second = report("0.1.0", 31);
    assert_ne!(first.run, second.run);
    assert_eq!(
        first.stable.canonical_json(),
        second.stable.canonical_json()
    );
    assert_eq!(first.stable_hash(), second.stable_hash());
}

#[test]
fn changing_only_the_harness_version_does_not_change_the_hash() {
    let old = report("0.1.0", 7);
    let new = report("9.9.9", 7);
    assert_ne!(old.run.harness_version, new.run.harness_version);
    assert_eq!(old.stable_hash(), new.stable_hash());
}

#[test]
fn no_run_record_field_appears_in_the_hashed_bytes() {
    let r = report("0.1.0", 7);
    let json = String::from_utf8(r.stable.canonical_json()).unwrap();
    for name in [
        "wall_time",
        "token",
        "spend",
        "started_at",
        "finished_at",
        "harness_version",
        "0.1.0",
    ] {
        assert!(!json.contains(name), "{name} leaked into {json}");
    }
}

#[test]
fn changing_the_context_file_content_changes_the_hash() {
    let a = stable_with_context(CONTEXT);
    let b = stable_with_context(b"# Rules\n\nRun the tests before you finish!\n");
    assert_ne!(a.context_hash(), b.context_hash());
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn every_stable_field_changes_the_hash() {
    let base = stable_with_context(CONTEXT);
    let h = |rev: &str, c: Condition, ctx: &[u8], rec: &[u8], o: Outcome| {
        StableResult::new(rev, c, content_hash(ctx), content_hash(rec), o)
            .unwrap()
            .hash()
    };
    let same = h(
        "task-rev-0001",
        Condition::Baseline,
        CONTEXT,
        RECORDING,
        Outcome::Pass,
    );
    assert_eq!(base.hash(), same);
    for (name, other) in [
        (
            "task revision",
            h(
                "task-rev-0002",
                Condition::Baseline,
                CONTEXT,
                RECORDING,
                Outcome::Pass,
            ),
        ),
        (
            "condition",
            h(
                "task-rev-0001",
                Condition::Edited,
                CONTEXT,
                RECORDING,
                Outcome::Pass,
            ),
        ),
        (
            "recording",
            h(
                "task-rev-0001",
                Condition::Baseline,
                CONTEXT,
                b"other",
                Outcome::Pass,
            ),
        ),
        (
            "outcome",
            h(
                "task-rev-0001",
                Condition::Baseline,
                CONTEXT,
                RECORDING,
                Outcome::Fail,
            ),
        ),
    ] {
        assert_ne!(base.hash(), other, "{name} did not change the hash");
    }
}

#[test]
fn outcome_is_exactly_pass_fail_or_error() {
    for (text, outcome) in [
        ("\"pass\"", Outcome::Pass),
        ("\"fail\"", Outcome::Fail),
        ("\"error\"", Outcome::Error),
    ] {
        assert_eq!(serde_json::from_str::<Outcome>(text).unwrap(), outcome);
        assert_eq!(serde_json::to_string(&outcome).unwrap(), text);
    }
    for bad in ["\"passed\"", "\"Pass\"", "\"timeout\"", "\"\"", "null"] {
        assert!(serde_json::from_str::<Outcome>(bad).is_err(), "{bad}");
    }
}

#[test]
fn malformed_fields_are_rejected_not_hashed() {
    let ok = content_hash(b"x");
    let new = |rev: &str, ctx: &str, rec: &str| {
        StableResult::new(rev, Condition::Baseline, ctx, rec, Outcome::Pass)
    };
    assert_eq!(new("", &ok, &ok).unwrap_err(), Error::EmptyTaskRevision);
    for bad in [
        "",
        "abc",
        &ok.to_uppercase(),
        &format!("{ok}0"),
        &"g".repeat(64),
    ] {
        assert_eq!(
            new("r", bad, &ok).unwrap_err(),
            Error::NotAContentHash {
                field: "context_hash"
            },
            "{bad}"
        );
        assert_eq!(
            new("r", &ok, bad).unwrap_err(),
            Error::NotAContentHash {
                field: "recording_id"
            },
            "{bad}"
        );
    }
    assert!(is_content_hash(&ok));
}

#[test]
fn a_stable_result_read_back_from_json_hashes_the_same() {
    let stable = stable_with_context(CONTEXT);
    let text = serde_json::to_string_pretty(&stable).unwrap();
    let back: StableResult = serde_json::from_str(&text).unwrap();
    assert_eq!(back.hash(), stable.hash());
}

#[test]
fn reading_a_stable_result_from_json_applies_the_same_checks() {
    let ok = content_hash(b"x");
    let text = format!(
        "{{\"task_revision\":\"r\",\"condition\":\"baseline\",\"context_hash\":\"nope\",\"recording_id\":\"{ok}\",\"outcome\":\"pass\"}}"
    );
    assert!(serde_json::from_str::<StableResult>(&text).is_err());
}
