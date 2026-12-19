use brieftrial_record::{
    AgentConfiguration, Exchange, GenerationParameters, Message, Recorder, Recording, Request,
    Response, ToolCall, ToolDefinition, load, save,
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

fn sample_generation() -> GenerationParameters {
    let mut parameters = GenerationParameters::new();
    parameters.insert("temperature".to_owned(), json!(0));
    parameters.insert("seed".to_owned(), json!(7));
    parameters
}

fn sample_agent() -> AgentConfiguration {
    AgentConfiguration {
        tools: vec!["read_file".to_owned(), "write_file".to_owned()],
        turn_limit: 20,
        wall_clock_timeout_ms: 600_000,
        model: "scripted-model".to_owned(),
        generation_parameters: sample_generation(),
    }
}

#[test]
fn a_recording_stores_run_metadata_and_the_final_patch_and_loads_back_equal() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");

    let mut recorder = Recorder::create(&path);
    recorder
        .set_run("scripted-model", sample_generation(), sample_agent())
        .expect("store run metadata");
    recorder
        .record(sample_request(), sample_response())
        .expect("record exchange");
    recorder
        .set_final_patch("diff --git a/src/lib.rs b/src/lib.rs\n")
        .expect("store final patch");

    let loaded = load(&path).expect("load recording");
    assert_eq!(loaded.version, brieftrial_record::VERSION);
    assert_eq!(loaded.model, "scripted-model");
    assert_eq!(loaded.generation_parameters, sample_generation());
    assert_eq!(loaded.agent_configuration, sample_agent());
    assert_eq!(loaded.final_patch, "diff --git a/src/lib.rs b/src/lib.rs\n");
    assert_eq!(loaded.exchanges.len(), 1);
    assert_eq!(loaded.exchanges[0].request, sample_request());
    assert!(loaded.exchanges[0].request.generation_parameters.is_empty());

    let again = dir.path().join("recording-again.json");
    save(&again, &loaded).expect("save loaded recording");
    assert_eq!(load(&again).expect("reload recording"), loaded);
}

#[test]
fn a_version_1_recording_still_loads() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("legacy.json");
    let mut request = sample_request();
    let response = sample_response();
    let mut request_json = serde_json::to_value(&request).expect("request JSON");
    request_json
        .as_object_mut()
        .expect("request object")
        .remove("generation_parameters");
    let legacy = json!({
        "format": "brieftrial-recording",
        "version": 1,
        "exchanges": [{
            "request": request_json,
            "response": response,
        }],
    });
    request.generation_parameters = GenerationParameters::new();
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&legacy).expect("legacy JSON"),
    )
    .expect("write legacy recording");

    let loaded = load(&path).expect("version 1 still loads");
    assert_eq!(loaded.format, "brieftrial-recording");
    assert_eq!(loaded.version, 1);
    assert_eq!(loaded.model, "scripted-model");
    assert!(loaded.generation_parameters.is_empty());
    assert_eq!(loaded.agent_configuration, AgentConfiguration::default());
    assert!(loaded.final_patch.is_empty());
    assert_eq!(loaded.exchanges.len(), 1);
    assert_eq!(loaded.exchanges[0].request, request);
    assert!(loaded.exchanges[0].request.generation_parameters.is_empty());
    assert_eq!(loaded.exchanges[0].response, response);
}

#[test]
fn a_request_stores_generation_parameters_and_loads_back_equal() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("recording.json");

    let mut request = sample_request();
    request.generation_parameters = sample_generation();
    let mut recorder = Recorder::create(&path);
    recorder
        .record(request.clone(), sample_response())
        .expect("record exchange");

    let loaded = load(&path).expect("load recording");
    assert_eq!(loaded.exchanges[0].request, request);
    assert_eq!(
        loaded.exchanges[0].request.generation_parameters,
        sample_generation()
    );

    let stored = std::fs::read_to_string(&path).expect("read stored recording");
    let value: serde_json::Value = serde_json::from_str(&stored).expect("stored recording is JSON");
    assert_eq!(
        value["exchanges"][0]["request"]["generation_parameters"]["temperature"],
        0
    );
    assert_eq!(
        value["exchanges"][0]["request"]["generation_parameters"]["seed"],
        7
    );
}
