use std::fs;
use std::process::Command;

use brieftrial_runner::{Container, MODEL_ACCESS, prepare_workspace};

#[test]
fn model_access_is_the_host_side_controller() {
    assert_eq!(MODEL_ACCESS, "host-side controller");
    let recorded = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/model-access.txt"))
        .expect("model-access.txt");
    assert!(
        recorded.starts_with("host-side controller"),
        "runner must record the host-side controller, got {recorded}"
    );
}

#[test]
fn the_agent_filesystem_contains_no_verifier_file() {
    let fixture = tempfile::tempdir().expect("fixture");
    let workspace_src = fixture.path().join("workspace");
    let verifier = fixture.path().join("verifier");
    fs::create_dir_all(&workspace_src).expect("workspace");
    fs::create_dir_all(&verifier).expect("verifier");
    fs::write(workspace_src.join("task.txt"), "visible task file\n").expect("task file");
    fs::write(verifier.join("hidden_check.sh"), "#!/bin/sh\nexit 1\n").expect("verifier file");

    let workspace = fixture.path().join("agent-workspace");
    prepare_workspace(&workspace_src, &workspace).expect("copy workspace");

    let socket_dir = tempfile::tempdir().expect("socket dir");
    let agent = fixture.path().join("agent");
    fs::write(&agent, b"not the real agent").expect("placeholder mount");

    let container =
        Container::start(&workspace, socket_dir.path(), &agent).expect("start container");
    assert_eq!(
        container.network_mode().expect("network mode"),
        "none",
        "the task container must have no network"
    );

    let mounts = Command::new("docker")
        .args([
            "exec",
            container.id(),
            "find",
            "/work",
            "/agent",
            "/run/brieftrial",
        ])
        .output()
        .expect("list the mounted filesystem the agent can see");
    let root = Command::new("docker")
        .args(["exec", container.id(), "find", "/", "-xdev"])
        .output()
        .expect("list the container filesystem the agent can see");
    assert!(
        mounts.status.success() && root.status.success(),
        "listing failed: {}{}",
        String::from_utf8_lossy(&mounts.stderr),
        String::from_utf8_lossy(&root.stderr)
    );
    let listing = format!(
        "{}{}",
        String::from_utf8_lossy(&mounts.stdout),
        String::from_utf8_lossy(&root.stdout)
    );
    let paths: Vec<&str> = listing.lines().collect();

    assert!(
        paths.contains(&"/work/task.txt"),
        "the agent should see the task file, listing:\n{listing}"
    );
    assert!(
        !paths.iter().any(|path| path.contains("hidden_check")),
        "verifier file is visible to the agent:\n{listing}"
    );
    assert!(
        !paths.iter().any(|path| path.contains("verifier")),
        "verifier directory is visible to the agent:\n{listing}"
    );
    let host_verifier = verifier.join("hidden_check.sh");
    assert!(
        !paths
            .iter()
            .any(|path| *path == host_verifier.to_string_lossy().as_ref()),
        "host verifier path is visible to the agent:\n{listing}"
    );
}
