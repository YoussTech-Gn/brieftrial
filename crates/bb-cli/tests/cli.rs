use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bb() -> Command {
    Command::new(env!("CARGO_BIN_EXE_bb"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> PathBuf {
    repo_root().join("tasks/001")
}

#[test]
fn missing_command_exits_nonzero_with_usage() {
    let output = bb().output().expect("bb");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("missing command"), "{err}");
    assert!(err.contains("bb run"), "{err}");
}

#[test]
fn unknown_command_exits_nonzero() {
    let output = bb().arg("serve").output().expect("bb");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("unknown command serve"), "{err}");
}

#[test]
fn run_refuses_a_live_model_name() {
    let output = bb()
        .args([
            "run",
            "--task",
            fixture().to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            "/tmp/bb-cli-live-refused",
            "--model",
            "live",
            "--task-revision",
            "test-rev",
        ])
        .output()
        .expect("bb");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no live model call"), "{err}");
}

#[test]
fn run_replay_and_compare_on_the_first_fixture() {
    let root = tempfile_dir();
    let run_out = root.join("run");
    let run = bb()
        .args([
            "run",
            "--task",
            fixture().to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            run_out.to_str().unwrap(),
            "--task-revision",
            "test-rev",
        ])
        .output()
        .expect("bb run");
    assert!(
        run.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let run_stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run_stdout.contains("scripted fake model: no live model call"),
        "{run_stdout}"
    );
    assert!(run_out.join("recording.json").is_file());
    assert!(run_out.join("report.json").is_file());

    let replay_a = root.join("replay-a");
    let replay_b = root.join("replay-b");
    for out in [&replay_a, &replay_b] {
        let replay = bb()
            .args([
                "replay",
                "--recording",
                run_out.join("recording.json").to_str().unwrap(),
                "--task",
                fixture().to_str().unwrap(),
                "--condition",
                "baseline",
                "--out",
                out.to_str().unwrap(),
                "--task-revision",
                "test-rev",
            ])
            .output()
            .expect("bb replay");
        assert!(
            replay.status.success(),
            "replay failed: {}",
            String::from_utf8_lossy(&replay.stderr)
        );
    }

    let compare = bb()
        .args([
            "compare",
            replay_a.join("report.json").to_str().unwrap(),
            replay_b.join("report.json").to_str().unwrap(),
        ])
        .output()
        .expect("bb compare");
    assert!(
        compare.status.success(),
        "compare failed: {}",
        String::from_utf8_lossy(&compare.stderr)
    );
    let compare_stdout = String::from_utf8_lossy(&compare.stdout);
    assert!(
        compare_stdout.contains("stable results match: yes"),
        "{compare_stdout}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn replay_stops_when_the_context_file_changes() {
    let root = tempfile_dir();
    let run_out = root.join("run");
    let run = bb()
        .args([
            "run",
            "--task",
            fixture().to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            run_out.to_str().unwrap(),
            "--task-revision",
            "test-rev",
        ])
        .output()
        .expect("bb run");
    assert!(
        run.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );

    let altered = root.join("task");
    copy_dir(&fixture(), &altered);
    let context = altered.join("context/full.md");
    let mut text = fs::read_to_string(&context).expect("context");
    text.push_str("\nChanged instruction.\n");
    fs::write(&context, text).expect("write context");

    let replay = bb()
        .args([
            "replay",
            "--recording",
            run_out.join("recording.json").to_str().unwrap(),
            "--task",
            altered.to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            root.join("replay").to_str().unwrap(),
            "--task-revision",
            "test-rev",
        ])
        .output()
        .expect("bb replay");
    assert!(!replay.status.success());
    let err = String::from_utf8_lossy(&replay.stderr);
    assert!(err.contains("replay stopped at turn"), "{err}");
    assert!(err.contains("context"), "{err}");

    let _ = fs::remove_dir_all(&root);
}

fn tempfile_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "bb-cli-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).expect("temp");
    path
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("dest");
    for entry in fs::read_dir(source).expect("read") {
        let entry = entry.expect("entry");
        let to = destination.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).expect("copy");
        }
    }
}
