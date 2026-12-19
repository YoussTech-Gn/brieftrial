use std::fs;
use std::path::PathBuf;
use std::process::Command;

use brieftrial_runner::{ModelResponse, ScriptedModel, Task, ToolCall, run_task};
use serde_json::json;

fn build_agent() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let status = Command::new("cargo")
        .args([
            "build",
            "--manifest-path",
            manifest.to_str().expect("manifest path"),
            "--bin",
            "agent",
            "--target",
            "x86_64-unknown-linux-musl",
        ])
        .status()
        .expect("build the agent binary");
    assert!(status.success(), "agent binary failed to build");
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/x86_64-unknown-linux-musl/debug/agent")
}

#[test]
fn a_scripted_model_run_writes_the_file_the_model_asked_for() {
    let agent = build_agent();
    let fixture = tempfile::tempdir().expect("fixture");
    let workspace = fixture.path().join("workspace");
    fs::create_dir_all(&workspace).expect("workspace");
    fs::write(workspace.join("context.txt"), "Write the answer file.\n").expect("context");
    fs::write(
        workspace.join("prompt.txt"),
        "Create answer.txt containing 42.\n",
    )
    .expect("prompt");
    fs::write(workspace.join("model.txt"), "scripted\n").expect("model name");

    let mut model = ScriptedModel::new(vec![
        ModelResponse {
            content: None,
            tool_calls: vec![ToolCall {
                id: "call-write".to_owned(),
                name: "write_file".to_owned(),
                arguments: json!({"path": "answer.txt", "content": "42\n"}),
            }],
        },
        ModelResponse {
            content: Some("Wrote the answer.".to_owned()),
            tool_calls: Vec::new(),
        },
    ]);

    let outcome = run_task(
        &Task {
            workspace: workspace.clone(),
            context: "Write the answer file.\n".to_owned(),
            prompt: "Create answer.txt containing 42.\n".to_owned(),
            model_name: "scripted".to_owned(),
            agent_bin: agent,
            verifier: None,
        },
        &mut model,
    )
    .expect("scripted run");

    assert_eq!(
        fs::read_to_string(workspace.join("answer.txt")).expect("answer"),
        "42\n"
    );
    assert_eq!(model.requests().len(), 2);
    assert_eq!(outcome.requests.len(), 2);
    let second = &outcome.requests[1];
    let linked = second.messages.iter().any(|message| {
        matches!(
            message,
            brieftrial_runner::Message::Tool { call_id, content }
                if call_id == "call-write" && content == "written"
        )
    });
    assert!(
        linked,
        "the second request must keep the tool result on call-write"
    );
    assert!(
        !outcome
            .visible_files
            .iter()
            .any(|path| path.contains("verifier")),
        "scripted run exposed a verifier path"
    );
}
