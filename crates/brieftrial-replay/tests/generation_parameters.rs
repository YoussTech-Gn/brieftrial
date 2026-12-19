//! Written from docs/contract.md (Replay) and task BB-3b, not from the engine.
//!
//! The contract lists generation parameters between the model and the context
//! text as a field that decides a match.

use brieftrial_record::{
    Exchange, GenerationParameters, Message, Recording, Request, Response, ToolDefinition, save,
};
use brieftrial_replay::{Error, Field, Replay};
use serde_json::{Value, json};

fn params(pairs: &[(&str, Value)]) -> GenerationParameters {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn request(parameters: GenerationParameters) -> Request {
    let mut request = Request::new(
        "m",
        "Edit only the listed paths.",
        vec![
            Message::System {
                content: "You are a coding agent.".to_owned(),
            },
            Message::User {
                content: "Fix the failing test.".to_owned(),
            },
        ],
        vec![ToolDefinition {
            name: "read".to_owned(),
            description: "read tool".to_owned(),
            parameters: json!({"type": "object"}),
        }],
    )
    .expect("request is valid");
    request.generation_parameters = parameters;
    request
}

fn recorded_params() -> GenerationParameters {
    params(&[
        ("temperature", json!(0.0)),
        ("max_tokens", json!(4096)),
        ("stop", json!(["END", "STOP"])),
    ])
}

fn recording(first: Request) -> Recording {
    let mut recording = Recording::new();
    recording.exchanges = vec![Exchange {
        request: first,
        response: Response {
            content: Some("done".to_owned()),
            tool_calls: Vec::new(),
        },
    }];
    recording
}

fn replay_of(parameters: GenerationParameters) -> Replay {
    Replay::new(recording(request(parameters))).expect("recording is valid")
}

fn mismatch(error: Error) -> brieftrial_replay::Mismatch {
    match error {
        Error::Mismatch(m) => m,
        other => panic!("expected a mismatch, got {other}"),
    }
}

fn serve_changed(changed: GenerationParameters) -> brieftrial_replay::Mismatch {
    let mut replay = replay_of(recorded_params());
    mismatch(
        replay
            .serve(&request(changed))
            .expect_err("a changed parameter must not match"),
    )
}

#[test]
fn equal_parameters_match_and_serve_the_recorded_response() {
    let mut replay = replay_of(recorded_params());
    let served = replay.serve(&request(recorded_params())).expect("matches");
    assert_eq!(served.response.content.as_deref(), Some("done"));
}

#[test]
fn a_changed_value_stops_at_that_turn_and_names_the_parameter() {
    let mut changed = recorded_params();
    changed.insert("temperature".to_owned(), json!(0.7));
    let m = serve_changed(changed);
    assert_eq!(m.turn, 0);
    assert_eq!(m.field, Field::GenerationParameters);
    assert!(m.location.contains("temperature"), "{}", m.location);
    assert!(m.to_string().contains("generation parameters"), "{m}");
}

#[test]
fn the_message_never_repeats_parameter_values() {
    let mut changed = recorded_params();
    changed.insert("temperature".to_owned(), json!(0.7391));
    let m = serve_changed(changed);
    assert!(!m.to_string().contains("0.7391"), "{m}");
}

#[test]
fn an_added_parameter_is_a_mismatch_naming_it() {
    let mut changed = recorded_params();
    changed.insert("top_p".to_owned(), json!(0.9));
    let m = serve_changed(changed);
    assert_eq!(m.field, Field::GenerationParameters);
    assert!(m.location.contains("top_p"), "{}", m.location);
}

#[test]
fn a_removed_parameter_is_a_mismatch_naming_it() {
    let mut changed = recorded_params();
    changed.remove("max_tokens");
    let m = serve_changed(changed);
    assert_eq!(m.field, Field::GenerationParameters);
    assert!(m.location.contains("max_tokens"), "{}", m.location);
}

#[test]
fn a_change_inside_a_structured_value_names_the_parameter() {
    let mut changed = recorded_params();
    changed.insert("stop".to_owned(), json!(["STOP", "END"]));
    let m = serve_changed(changed);
    assert_eq!(m.field, Field::GenerationParameters);
    assert!(m.location.contains("stop"), "{}", m.location);
}

#[test]
fn an_unknown_parameter_is_compared_like_a_known_one() {
    let recorded = params(&[("provider_extension", json!({"mode": "a"}))]);
    let mut replay = replay_of(recorded);
    let changed = params(&[("provider_extension", json!({"mode": "b"}))]);
    let m = mismatch(replay.serve(&request(changed)).unwrap_err());
    assert_eq!(m.field, Field::GenerationParameters);
    assert!(m.location.contains("provider_extension"), "{}", m.location);
}

#[test]
fn a_recording_without_parameters_does_not_match_a_request_that_has_them() {
    let mut replay = replay_of(GenerationParameters::new());
    let m = mismatch(replay.serve(&request(recorded_params())).unwrap_err());
    assert_eq!(m.field, Field::GenerationParameters);
}

#[test]
fn the_model_is_named_before_the_parameters_and_the_parameters_before_the_context() {
    let mut changed = request(params(&[("temperature", json!(1.0))]));
    changed.context = "different".to_owned();
    let mut replay = replay_of(recorded_params());
    let m = mismatch(replay.serve(&changed).unwrap_err());
    assert_eq!(m.field, Field::GenerationParameters);

    changed.model = "other-model".to_owned();
    let mut replay = replay_of(recorded_params());
    let m = mismatch(replay.serve(&changed).unwrap_err());
    assert_eq!(m.field, Field::Model);
}

#[test]
fn replay_stays_stopped_after_a_parameter_mismatch() {
    let mut replay = replay_of(recorded_params());
    let mut changed = recorded_params();
    changed.insert("temperature".to_owned(), json!(0.7));
    let first = mismatch(replay.serve(&request(changed)).unwrap_err());
    let again = mismatch(replay.serve(&request(recorded_params())).unwrap_err());
    assert_eq!(again, first);
}

#[test]
fn parameters_survive_storage_and_still_decide_the_match() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("run.json");
    save(&path, &recording(request(recorded_params()))).expect("saved");

    let mut same = Replay::open(&path).expect("opened");
    same.serve(&request(recorded_params())).expect("matches");

    let mut changed = recorded_params();
    changed.insert("temperature".to_owned(), json!(0.7));
    let mut other = Replay::open(&path).expect("opened");
    let m = mismatch(other.serve(&request(changed)).unwrap_err());
    assert_eq!(m.field, Field::GenerationParameters);
}
