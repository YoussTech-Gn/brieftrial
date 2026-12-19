//! Copies the agent's changes out as a patch, applies them to a clean snapshot,
//! and runs the hidden verifier there with no network.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::UNIX_EPOCH;

use crate::Error;
use crate::controller::prepare_workspace;

/// Result of running the verifier on the patched clean snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verification {
    pub exit_code: i32,
    pub log: String,
}

/// Unified diff from `before` to `after`. An empty string means no change.
///
/// Paths in the patch are `a/...` and `b/...`, so `patch -p1` can apply it
/// inside a clean snapshot whose directory name is unrelated.
///
/// The patch is stored in the recording, and the recording's content hash is
/// part of the stable result. `diff` prints each file's modification time in
/// the header, so every staged file gets the same fixed time first: otherwise
/// two runs with the same exchanges would hash differently.
pub fn diff(before: &Path, after: &Path) -> Result<String, Error> {
    let stage = tempfile_dir()?;
    let staged_before = stage.join("a");
    let staged_after = stage.join("b");
    prepare_workspace(before, &staged_before)?;
    prepare_workspace(after, &staged_after)?;
    reset_modification_times(&stage)?;
    let output = Command::new("diff")
        .args(["-ruN", "a", "b"])
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .current_dir(&stage)
        .output()
        .map_err(|source| Error::Io {
            path: "diff".into(),
            source,
        })?;
    let _ = fs::remove_dir_all(&stage);
    match output.status.code() {
        Some(0) | Some(1) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        _ => Err(Error::Task(format!(
            "diff failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))),
    }
}

fn reset_modification_times(dir: &Path) -> Result<(), Error> {
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Error::Io { path, source }
    };
    for entry in fs::read_dir(dir).map_err(io(dir))? {
        let path = entry.map_err(io(dir))?.path();
        let kind = fs::symlink_metadata(&path).map_err(io(&path))?.file_type();
        if kind.is_dir() {
            reset_modification_times(&path)?;
        } else if kind.is_file() {
            fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(UNIX_EPOCH))
                .map_err(io(&path))?;
        }
    }
    Ok(())
}

/// Applies `patch` to a clean copy of `snapshot` and runs `verifier` there
/// with no network. The agent's own workspace is not the directory checked.
pub fn apply_and_verify(
    snapshot: &Path,
    patch: &str,
    verifier: &Path,
) -> Result<Verification, Error> {
    let clean = tempfile_dir()?;
    prepare_workspace(snapshot, &clean)?;
    apply_patch(&clean, patch)?;
    let result = run_verifier(verifier, &clean);
    let _ = fs::remove_dir_all(&clean);
    result
}

fn apply_patch(workspace: &Path, patch: &str) -> Result<(), Error> {
    if patch.is_empty() {
        return Ok(());
    }
    let patch_file = workspace.join(".brieftrial.patch");
    fs::write(&patch_file, patch).map_err(|source| Error::Io {
        path: patch_file.clone(),
        source,
    })?;
    let output = Command::new("patch")
        .args(["-p1", "--no-backup-if-mismatch", "-d"])
        .arg(workspace)
        .arg("-i")
        .arg(&patch_file)
        .output()
        .map_err(|source| Error::Io {
            path: "patch".into(),
            source,
        })?;
    fs::remove_file(&patch_file).map_err(|source| Error::Io {
        path: patch_file,
        source,
    })?;
    if !output.status.success() {
        return Err(Error::Task(format!(
            "patch did not apply: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(())
}

fn run_verifier(verifier: &Path, workspace: &Path) -> Result<Verification, Error> {
    // A new network namespace has only loopback, so the verifier cannot reach
    // the network even when it runs on the host and needs the host toolchain.
    let output = Command::new("unshare")
        .args(["--net", "--map-root-user", "--"])
        .arg(verifier)
        .arg(workspace)
        .output()
        .map_err(|source| Error::Io {
            path: "unshare".into(),
            source,
        })?;
    let mut log = String::from_utf8_lossy(&output.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(Verification {
        exit_code: output.status.code().unwrap_or(2),
        log,
    })
}

fn tempfile_dir() -> Result<std::path::PathBuf, Error> {
    let path = std::env::temp_dir().join(format!(
        "brieftrial-verify-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&path).map_err(|source| Error::Io {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_change_gives_the_same_patch_at_different_times() {
        let root = tempfile_dir().expect("temp dir");
        let before = root.join("before");
        let after = root.join("after");
        fs::create_dir_all(before.join("src")).expect("before dir");
        fs::create_dir_all(after.join("src")).expect("after dir");
        fs::write(before.join("src/lib.rs"), "fn answer() -> u32 { 1 }\n").expect("before file");
        fs::write(after.join("src/lib.rs"), "fn answer() -> u32 { 2 }\n").expect("after file");
        fs::write(after.join("src/new.rs"), "fn added() {}\n").expect("new file");

        let first = diff(&before, &after).expect("first diff");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(after.join("src/lib.rs"), "fn answer() -> u32 { 2 }\n").expect("rewrite");
        let second = diff(&before, &after).expect("second diff");
        let _ = fs::remove_dir_all(&root);

        assert!(first.contains("+fn answer() -> u32 { 2 }"), "{first}");
        assert!(first.contains("+fn added() {}"), "{first}");
        assert_eq!(first, second);
    }
}
