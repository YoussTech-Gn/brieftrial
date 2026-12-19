use bb_record::{
    Exchange, Message, Recorder, Recording, Request, Response, ToolCall, ToolDefinition, load, save,
};
use serde_json::json;

fn sample_request() -> Request {
    Request::new(
        "scripted-model",
        "Read the task, then edit only the listed paths.",
        vec![
            Message::System {
                content: "You are a coding agent.".to_owned(),
            },
            Message::User {
                content: "Fix the failing test.".to_owned(),
            },
            Message::Assistant {
                content: None,
                tool_calls: vec![
                    ToolCall {
                        id: "call-read".to_owned(),
                        name: "read_file".to_owned(),
                        arguments: json!({"path": "src/lib.rs"}),
                    },
                    ToolCall {
                        id: "call-test".to_owned(),
                        name: "run_tests".to_owned(),
                        arguments: json!({"package": "demo"}),
                    },
                ],
            },
            // Results arrive in the opposite order from the calls. The stored
            // link has to follow the call id, not this order.
            Message::Tool {
                call_id: "call-test".to_owned(),
                content: "test failed: expected 2, found 1".to_owned(),
            },
            Message::Tool {
                call_id: "call-read".to_owned(),
                content: "pub fn answer() -> u32 { 1 }".to_owned(),
            },
        ],
        vec![
            ToolDefinition {
                name: "read_file".to_owned(),
                description: "Read one file.".to_owned(),
                parameters: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
            },
            ToolDefinition {
                name: "run_tests".to_owned(),
                description: "Run the package tests.".to_owned(),
                parameters: json!({"type": "object", "properties": {"package": {"type": "string"}}}),
            },
        ],
    )
    .expect("sample request is valid")
}

fn sample_response() -> Response {
    Response {
        content: Some("The test expected 2 and the function returns 1.".to_owned()),
        tool_calls: Vec::new(),
    }
}

#[test]
fn a_recorded_exchange_round_trips_through_storage_unchanged() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");

    let mut recorder = Recorder::create(&path);
    let request = sample_request();
    let response = sample_response();
    recorder
        .record(request.clone(), response.clone())
        .expect("record exchange");

    let loaded = load(&path).expect("load recording");
    assert_eq!(loaded.exchanges.len(), 1);
    assert_eq!(loaded.exchanges[0].request, request);
    assert_eq!(loaded.exchanges[0].response, response);

    let again = dir.path().join("recording-again.json");
    save(&again, &loaded).expect("save loaded recording");
    let reloaded = load(&again).expect("reload recording");
    assert_eq!(reloaded, loaded);
}

#[test]
fn the_stored_request_keeps_each_tool_result_with_its_call() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");

    let mut recorder = Recorder::create(&path);
    recorder
        .record(sample_request(), sample_response())
        .expect("record exchange");

    let stored = std::fs::read_to_string(&path).expect("read stored recording");
    let value: serde_json::Value = serde_json::from_str(&stored).expect("stored recording is JSON");
    let links = value["exchanges"][0]["request"]["tool_links"]
        .as_array()
        .expect("stored request keeps tool_links");

    assert_eq!(links.len(), 2);
    assert_eq!(links[0]["call_id"], "call-read");
    assert_eq!(links[0]["arguments"]["path"], "src/lib.rs");
    assert_eq!(links[0]["result"], "pub fn answer() -> u32 { 1 }");
    assert_eq!(links[1]["call_id"], "call-test");
    assert_eq!(links[1]["arguments"]["package"], "demo");
    assert_eq!(links[1]["result"], "test failed: expected 2, found 1");

    let loaded = load(&path).expect("load recording");
    let request = &loaded.exchanges[0].request;
    assert_eq!(request.tool_links[0].call_id, "call-read");
    assert_eq!(
        request.tool_links[0].result.as_deref(),
        Some("pub fn answer() -> u32 { 1 }")
    );
    assert_eq!(request.tool_links[1].call_id, "call-test");
    assert_eq!(
        request.tool_links[1].result.as_deref(),
        Some("test failed: expected 2, found 1")
    );
}

#[test]
fn a_tool_result_without_its_call_is_not_recorded() {
    let err = Request::new(
        "scripted-model",
        "context",
        vec![Message::Tool {
            call_id: "missing".to_owned(),
            content: "no call".to_owned(),
        }],
        Vec::new(),
    )
    .expect_err("a result with no call must be rejected");
    let message = err.to_string();
    assert!(
        message.contains("missing"),
        "error should name the unmatched call, got {message}"
    );
}

#[test]
fn opening_a_recording_continues_from_the_stored_exchanges() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");

    let mut recorder = Recorder::create(&path);
    recorder
        .record(sample_request(), sample_response())
        .expect("record first exchange");

    let mut resumed = Recorder::open(&path).expect("open recording");
    let second = Request::new(
        "scripted-model",
        "Read the task, then edit only the listed paths.",
        vec![Message::User {
            content: "Continue.".to_owned(),
        }],
        Vec::new(),
    )
    .expect("second request");
    resumed
        .record(
            second.clone(),
            Response {
                content: Some("Done.".to_owned()),
                tool_calls: Vec::new(),
            },
        )
        .expect("record second exchange");

    let loaded = load(&path).expect("load continued recording");
    assert_eq!(loaded.exchanges.len(), 2);
    assert_eq!(loaded.exchanges[1].request, second);
}

#[test]
fn an_empty_recording_round_trips() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("empty.json");
    let recording = Recording::new();
    save(&path, &recording).expect("save empty recording");
    assert_eq!(load(&path).expect("load empty recording"), recording);
}

#[test]
fn a_stored_link_that_disagrees_with_the_messages_is_rejected() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");
    let mut recording = Recording::new();
    let mut request = sample_request();
    request.tool_links.swap(0, 1);
    recording.exchanges.push(Exchange {
        request,
        response: sample_response(),
    });

    let err = save(&path, &recording).expect_err("swapped links must not be stored");
    assert!(
        err.to_string().contains("tool links"),
        "error should say the links do not match, got {err}"
    );
}
