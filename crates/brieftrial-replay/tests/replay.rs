//! Written from docs/contract.md (Replay) and task BB-3, not from the engine.

use brieftrial_record::{
    Exchange, Message, Recording, Request, Response, ToolCall, ToolDefinition, save,
};
use brieftrial_replay::{Error, Field, Replay};
use serde_json::{Value, json};

fn tool(name: &str) -> ToolDefinition {
    ToolDefinition {
        name: name.to_owned(),
        description: format!("{name} tool"),
        parameters: json!({"type": "object"}),
    }
}

fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments,
    }
}

fn user(text: &str) -> Message {
    Message::User {
        content: text.to_owned(),
    }
}

fn result(id: &str, text: &str) -> Message {
    Message::Tool {
        call_id: id.to_owned(),
        content: text.to_owned(),
    }
}

fn assistant(calls: Vec<ToolCall>) -> Message {
    Message::Assistant {
        content: None,
        tool_calls: calls,
    }
}

fn request(model: &str, context: &str, messages: Vec<Message>) -> Request {
    Request::new(model, context, messages, vec![tool("read"), tool("test")])
        .expect("request is valid")
}

fn system_and_task() -> Vec<Message> {
    vec![
        Message::System {
            content: "You are a coding agent.".to_owned(),
        },
        user("Fix the failing test."),
    ]
}

/// Three turns. Turn 0 calls two tools; their results are recorded in the
/// opposite order from the calls. Turn 1 makes a third call. Turn 2 ends.
struct Script {
    turn0: Request,
    turn1: Request,
    turn2: Request,
}

fn calls_ab() -> Vec<ToolCall> {
    vec![
        call("a", "read", json!({"path": "src/lib.rs"})),
        call("b", "test", json!({"package": "demo"})),
    ]
}

fn script() -> Script {
    let ctx = "Edit only the listed paths.";
    let turn0 = request("m", ctx, system_and_task());

    let mut m1 = system_and_task();
    m1.push(assistant(calls_ab()));
    m1.push(result("b", "failed: expected 2"));
    m1.push(result("a", "fn answer() -> u32 { 1 }"));
    let turn1 = request("m", ctx, m1.clone());

    m1.push(assistant(vec![call(
        "c",
        "read",
        json!({"path": "Cargo.toml"}),
    )]));
    m1.push(result("c", "[package]"));
    let turn2 = request("m", ctx, m1);

    Script {
        turn0,
        turn1,
        turn2,
    }
}

fn recording(s: &Script) -> Recording {
    let reply = |content: Option<&str>, tool_calls: Vec<ToolCall>| Response {
        content: content.map(str::to_owned),
        tool_calls,
    };
    let mut r = Recording::new();
    r.exchanges = vec![
        Exchange {
            request: s.turn0.clone(),
            response: reply(None, calls_ab()),
        },
        Exchange {
            request: s.turn1.clone(),
            response: reply(None, vec![call("c", "read", json!({"path": "Cargo.toml"}))]),
        },
        Exchange {
            request: s.turn2.clone(),
            response: reply(Some("done"), Vec::new()),
        },
    ];
    r
}

fn replay() -> Replay {
    Replay::new(recording(&script())).expect("recording is valid")
}

fn mismatch(error: Error) -> brieftrial_replay::Mismatch {
    match error {
        Error::Mismatch(m) => m,
        other => panic!("expected a mismatch, got {other}"),
    }
}

/// Serves turn 0 and 1 unchanged, then sends `changed` as turn 2.
fn diverge_at_turn_2(changed: Request) -> brieftrial_replay::Mismatch {
    let s = script();
    let mut replay = replay();
    replay.serve(&s.turn0).expect("turn 0");
    replay.serve(&s.turn1).expect("turn 1");
    mismatch(replay.serve(&changed).expect_err("must not match"))
}

#[test]
fn an_unchanged_run_gets_every_recorded_response() {
    let s = script();
    let mut replay = replay();
    assert_eq!(
        replay.serve(&s.turn0).unwrap().response.tool_calls,
        calls_ab()
    );
    replay.serve(&s.turn1).unwrap();
    let last = replay.serve(&s.turn2).unwrap();
    assert_eq!(last.response.content.as_deref(), Some("done"));
    assert_eq!(replay.remaining(), 0);
}

#[test]
fn changing_the_context_text_stops_at_that_turn_and_names_context() {
    let s = script();
    let mut changed = s.turn2.clone();
    changed.context = "Edit any path you like.".to_owned();
    let m = diverge_at_turn_2(changed);
    assert_eq!((m.turn, m.field), (2, Field::Context));
}

#[test]
fn changing_one_instruction_in_the_messages_names_messages_and_where() {
    let s = script();
    let mut changed = s.turn1.clone();
    changed.messages[0] = Message::System {
        content: "You are a careless coding agent.".to_owned(),
    };
    let mut replay = replay();
    replay.serve(&s.turn0).unwrap();
    let m = mismatch(replay.serve(&changed).unwrap_err());
    assert_eq!((m.turn, m.field), (1, Field::Messages));
    assert!(m.location.contains("messages[0]"), "{}", m.location);
}

#[test]
fn each_other_meaningful_field_is_named_when_it_changes() {
    let s = script();

    let mut model = s.turn2.clone();
    model.model = "other-model".to_owned();
    assert_eq!(diverge_at_turn_2(model).field, Field::Model);

    let mut tools = s.turn2.clone();
    tools.tools[1].description = "run everything".to_owned();
    assert_eq!(diverge_at_turn_2(tools).field, Field::Tools);

    // Same call, same id, different arguments.
    let mut args = s.turn2.clone();
    if let Message::Assistant { tool_calls, .. } = &mut args.messages[2] {
        tool_calls[0].arguments = json!({"path": "src/main.rs"});
    }
    args.tool_links = Request::new(
        args.model.clone(),
        args.context.clone(),
        args.messages.clone(),
        args.tools.clone(),
    )
    .unwrap()
    .tool_links;
    let m = diverge_at_turn_2(args);
    assert_eq!(m.field, Field::ToolCallArguments);
    assert!(m.location.contains('a'), "{}", m.location);

    let mut res = s.turn2.clone();
    res.messages[4] = result("a", "fn answer() -> u32 { 2 }");
    res.tool_links = Request::new(
        res.model.clone(),
        res.context.clone(),
        res.messages.clone(),
        res.tools.clone(),
    )
    .unwrap()
    .tool_links;
    let m = diverge_at_turn_2(res);
    assert_eq!(m.field, Field::ToolResult);
    assert!(m.location.contains('a'), "{}", m.location);
}

#[test]
fn reordering_the_tool_definitions_is_a_tools_mismatch() {
    let s = script();
    let mut changed = s.turn2.clone();
    changed.tools.reverse();
    let m = diverge_at_turn_2(changed);
    assert_eq!((m.turn, m.field), (2, Field::Tools));
    assert!(m.location.contains("tools[0]"), "{}", m.location);
}

#[test]
fn renaming_a_tool_call_id_is_a_mismatch() {
    let s = script();
    let mut changed = s.turn2.clone();
    if let Message::Assistant { tool_calls, .. } = &mut changed.messages[5] {
        tool_calls[0].id = "c2".to_owned();
    }
    changed.messages[6] = result("c2", "[package]");
    let changed = Request::new(
        changed.model.clone(),
        changed.context.clone(),
        changed.messages.clone(),
        changed.tools.clone(),
    )
    .expect("request with the new id is valid");
    let m = diverge_at_turn_2(changed);
    assert_eq!((m.turn, m.field), (2, Field::Messages));
    assert!(m.location.contains("messages[5]"), "{}", m.location);
}

#[test]
fn the_first_divergent_turn_is_reported_and_replay_stays_stopped() {
    let s = script();
    let mut bad1 = s.turn1.clone();
    bad1.context = "different".to_owned();
    let mut replay = replay();
    replay.serve(&s.turn0).unwrap();
    let first = mismatch(replay.serve(&bad1).unwrap_err());
    assert_eq!(first.turn, 1);
    // Even the correct turn 1 no longer gets an answer.
    let again = mismatch(replay.serve(&s.turn1).unwrap_err());
    assert_eq!(again, first);
}

#[test]
fn when_several_fields_differ_the_first_in_contract_order_is_named() {
    let s = script();
    let mut changed = s.turn0.clone();
    changed.tools.clear();
    changed.context = "different".to_owned();
    let mut replay = replay();
    let m = mismatch(replay.serve(&changed).unwrap_err());
    assert_eq!(m.field, Field::Context);
}

#[test]
fn request_ids_and_harness_timestamps_do_not_cause_a_mismatch() {
    let s = script();
    let mut replay = replay();
    for (n, turn) in [&s.turn0, &s.turn1, &s.turn2].into_iter().enumerate() {
        // The harness adds its own bookkeeping next to the request fields and
        // changes it on every run. Decoding drops it.
        let mut wire = serde_json::to_value(turn).unwrap();
        wire["request_id"] = json!(format!("req-{n}-new-run"));
        wire["created_at"] = json!(format!("2031-01-0{n}T00:00:00Z"));
        let request: Request = serde_json::from_value(wire).unwrap();
        replay
            .serve(&request)
            .unwrap_or_else(|e| panic!("turn {n}: {e}"));
    }
    assert_eq!(replay.remaining(), 0);
}

#[test]
fn results_arriving_in_another_order_stay_attached_to_their_call() {
    let s = script();
    let mut reordered = s.turn1.clone();
    reordered.messages.swap(3, 4);
    // The links are rebuilt by call id, so they are identical.
    assert_eq!(reordered.tool_links, s.turn1.tool_links);
    let mut replay = replay();
    replay.serve(&s.turn0).unwrap();
    replay
        .serve(&reordered)
        .expect("order of arrival is not a field");
}

#[test]
fn results_swapped_between_calls_are_a_mismatch_naming_a_call() {
    let s = script();
    let mut swapped = s.turn1.clone();
    swapped.messages[3] = result("b", "fn answer() -> u32 { 1 }");
    swapped.messages[4] = result("a", "failed: expected 2");
    swapped.tool_links = Request::new(
        swapped.model.clone(),
        swapped.context.clone(),
        swapped.messages.clone(),
        swapped.tools.clone(),
    )
    .unwrap()
    .tool_links;
    let mut replay = replay();
    replay.serve(&s.turn0).unwrap();
    let m = mismatch(replay.serve(&swapped).unwrap_err());
    assert_eq!((m.turn, m.field), (1, Field::ToolResult));
}

#[test]
fn recorded_tool_results_are_served_by_call_even_when_recorded_out_of_order() {
    let s = script();
    let mut replay = replay();
    let served = replay.serve(&s.turn0).unwrap();
    let got: Vec<(&str, &str)> = served
        .tool_results
        .iter()
        .map(|r| (r.call_id, r.content))
        .collect();
    assert_eq!(
        got,
        vec![
            ("a", "fn answer() -> u32 { 1 }"),
            ("b", "failed: expected 2")
        ]
    );
}

#[test]
fn a_response_with_no_recorded_result_has_none_to_serve() {
    let s = script();
    let mut replay = replay();
    replay.serve(&s.turn0).unwrap();
    replay.serve(&s.turn1).unwrap();
    assert!(replay.serve(&s.turn2).unwrap().tool_results.is_empty());
}

#[test]
fn asking_for_a_turn_the_recording_lacks_is_reported() {
    let s = script();
    let mut replay = replay();
    for t in [&s.turn0, &s.turn1, &s.turn2] {
        replay.serve(t).unwrap();
    }
    match replay.serve(&s.turn2) {
        Err(Error::Exhausted { turn: 3 }) => {}
        other => panic!("expected exhausted at turn 3, got {other:?}"),
    }
}

#[test]
fn an_inconsistent_request_is_rejected_without_advancing() {
    let s = script();
    let mut broken = s.turn0.clone();
    broken.messages.push(result("ghost", "no such call"));
    let mut replay = replay();
    assert!(matches!(replay.serve(&broken), Err(Error::Invalid(_))));
    assert_eq!(replay.remaining(), 3);
    replay.serve(&s.turn0).expect("replay is still at turn 0");
}

#[test]
fn a_stored_recording_replays_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("recording.json");
    save(&path, &recording(&script())).unwrap();
    let s = script();
    let mut replay = Replay::open(&path).unwrap();
    replay.serve(&s.turn0).unwrap();
    assert_eq!(replay.remaining(), 2);
}

#[test]
fn opening_a_missing_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Replay::open(&dir.path().join("none.json")),
        Err(Error::Load(_))
    ));
}
