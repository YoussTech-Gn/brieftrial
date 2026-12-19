use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use brieftrial_runner::{
    Container, ModelResponse, ScriptedModel, Task, ToolCall, prepare_workspace, run_task,
};
use serde_json::json;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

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
fn the_agent_visible_workspace_contains_no_git_history() {
    let fixture = tempfile::tempdir().expect("fixture");
    let source = fixture.path().join("source");
    fs::create_dir_all(&source).expect("source");
    fs::write(source.join("lib.rs"), "fn answer() -> u32 { 1 }\n").expect("original");
    git(&source, &["init"]);
    git(&source, &["add", "lib.rs"]);
    git(&source, &["commit", "-m", "original"]);
    fs::write(source.join("lib.rs"), "fn answer() -> u32 { 2 }\n").expect("later fix");
    git(&source, &["add", "lib.rs"]);
    git(&source, &["commit", "-m", "the real fix"]);

    let workspace = fixture.path().join("agent-workspace");
    prepare_workspace(&source, &workspace).expect("copy snapshot");
    assert!(
        !workspace.join(".git").exists(),
        "prepare_workspace must not copy git history"
    );

    let socket_dir = tempfile::tempdir().expect("socket dir");
    let agent = fixture.path().join("agent");
    fs::write(&agent, b"not the real agent").expect("placeholder mount");
    let container =
        Container::start(&workspace, socket_dir.path(), &agent).expect("start container");

    let listing = Command::new("docker")
        .args(["exec", container.id(), "find", "/work", "-name", ".git"])
        .output()
        .expect("search for git history");
    assert!(
        listing.status.success(),
        "listing failed: {}",
        String::from_utf8_lossy(&listing.stderr)
    );
    let found = String::from_utf8_lossy(&listing.stdout);
    assert!(
        found.trim().is_empty(),
        "git history is visible to the agent:\n{found}"
    );

    let hidden = Command::new("docker")
        .args(["exec", container.id(), "ls", "-la", "/work"])
        .output()
        .expect("list the workspace");
    let listing = String::from_utf8_lossy(&hidden.stdout);
    assert!(
        !listing.contains(".git"),
        "git history is visible to the agent:\n{listing}"
    );
}

#[test]
fn the_verifier_runs_on_a_clean_patched_snapshot_with_no_network() {
    let agent = build_agent();
    let fixture = tempfile::tempdir().expect("fixture");
    let source = fixture.path().join("source");
    fs::create_dir_all(&source).expect("source");
    fs::write(source.join("answer.txt"), "0\n").expect("original answer");
    git(&source, &["init"]);
    git(&source, &["add", "answer.txt"]);
    git(&source, &["commit", "-m", "original"]);

    let workspace = fixture.path().join("workspace");
    prepare_workspace(&source, &workspace).expect("copy snapshot");
    fs::write(workspace.join("context.txt"), "Write the answer file.\n").expect("context");
    fs::write(
        workspace.join("prompt.txt"),
        "Create answer.txt containing 42.\n",
    )
    .expect("prompt");
    fs::write(workspace.join("model.txt"), "scripted\n").expect("model name");

    let verifier = fixture.path().join("verify.sh");
    fs::write(
        &verifier,
        r#"#!/bin/sh
set -u
workspace=$1
# A reachable network would make this check meaningless.
if python3 -c "import socket; socket.create_connection(('1.1.1.1', 80), 2)" 2>/dev/null; then
    echo "verifier reached the network" >&2
    exit 2
fi
if [ -e "$workspace/.git" ]; then
    echo "clean snapshot still has git history" >&2
    exit 2
fi
if [ "$(cat "$workspace/answer.txt")" = "42" ]; then
    echo "outcome: pass"
    exit 0
fi
echo "outcome: fail"
exit 1
"#,
    )
    .expect("verifier");
    let mut permissions = fs::metadata(&verifier)
        .expect("verifier metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&verifier, permissions).expect("verifier executable");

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
            verifier: Some(verifier),
        },
        &mut model,
    )
    .expect("scripted run");

    assert!(
        outcome.patch.contains("answer.txt"),
        "patch must carry the agent's change, got:\n{}",
        outcome.patch
    );
    let verification = outcome.verification.expect("verifier ran");
    assert_eq!(
        verification.exit_code, 0,
        "verifier log:\n{}",
        verification.log
    );
    assert!(
        verification.log.contains("outcome: pass"),
        "verifier log:\n{}",
        verification.log
    );
}
