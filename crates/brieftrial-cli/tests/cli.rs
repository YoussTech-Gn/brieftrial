use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn brieftrial() -> Command {
    Command::new(env!("CARGO_BIN_EXE_brieftrial"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> PathBuf {
    repo_root().join("tasks/001")
}

#[test]
fn missing_command_exits_nonzero_with_usage() {
    let output = brieftrial().output().expect("brieftrial");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("missing command"), "{err}");
    assert!(err.contains("brieftrial run"), "{err}");
}

#[test]
fn unknown_command_exits_nonzero() {
    let output = brieftrial().arg("serve").output().expect("brieftrial");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("unknown command serve"), "{err}");
}

#[test]
fn run_refuses_a_live_model_name() {
    let output = brieftrial()
        .args([
            "run",
            "--task",
            fixture().to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            "/tmp/brieftrial-cli-live-refused",
            "--model",
            "live",
            "--task-revision",
            "test-rev",
        ])
        .output()
        .expect("brieftrial");
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no live model call"), "{err}");
}

#[test]
fn run_replay_and_compare_on_the_first_fixture() {
    let root = tempfile_dir();
    let run_out = root.join("run");
    let run = brieftrial()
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
        .expect("brieftrial run");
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
        let replay = brieftrial()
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
            .expect("brieftrial replay");
        assert!(
            replay.status.success(),
            "replay failed: {}",
            String::from_utf8_lossy(&replay.stderr)
        );
    }

    let compare = brieftrial()
        .args([
            "compare",
            replay_a.join("report.json").to_str().unwrap(),
            replay_b.join("report.json").to_str().unwrap(),
        ])
        .output()
        .expect("brieftrial compare");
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
    let run = brieftrial()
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
        .expect("brieftrial run");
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

    let replay = brieftrial()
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
        .expect("brieftrial replay");
    assert!(!replay.status.success());
    let err = String::from_utf8_lossy(&replay.stderr);
    assert!(err.contains("replay stopped at turn"), "{err}");
    assert!(err.contains("context"), "{err}");

    let _ = fs::remove_dir_all(&root);
}

fn tempfile_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "brieftrial-cli-test-{}-{}",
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

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

// Without --task-revision the revision is the last commit of the task
// directory, so a later commit elsewhere leaves the stable result unchanged.
#[test]
fn default_task_revision_ignores_commits_outside_the_task() {
    let root = tempfile_dir();
    let repo = root.join("repo");
    let task = repo.join("tasks/001");
    copy_tree(&fixture(), &task);
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "fixture"]);
    let fixture_commit = git(&repo, &["rev-parse", "HEAD"]);

    let run_out = root.join("run");
    let run = brieftrial()
        .args([
            "run",
            "--task",
            task.to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            run_out.to_str().unwrap(),
        ])
        .output()
        .expect("brieftrial run");
    assert!(
        run.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report = fs::read_to_string(run_out.join("report.json")).expect("report");
    assert!(report.contains(&fixture_commit), "{report}");

    fs::write(repo.join("unrelated.txt"), "later change\n").expect("write");
    git(&repo, &["add", "unrelated.txt"]);
    git(&repo, &["commit", "-q", "-m", "unrelated"]);

    let replay_out = root.join("replay");
    let replay = brieftrial()
        .args([
            "replay",
            "--recording",
            run_out.join("recording.json").to_str().unwrap(),
            "--task",
            task.to_str().unwrap(),
            "--condition",
            "baseline",
            "--out",
            replay_out.to_str().unwrap(),
        ])
        .output()
        .expect("brieftrial replay");
    assert!(
        replay.status.success(),
        "replay failed: {}",
        String::from_utf8_lossy(&replay.stderr)
    );

    let compare = brieftrial()
        .args([
            "compare",
            run_out.join("report.json").to_str().unwrap(),
            replay_out.join("report.json").to_str().unwrap(),
        ])
        .output()
        .expect("brieftrial compare");
    let compare_stdout = String::from_utf8_lossy(&compare.stdout);
    assert!(
        compare_stdout.contains("stable results match: yes"),
        "{compare_stdout}"
    );

    let _ = fs::remove_dir_all(&root);
}
