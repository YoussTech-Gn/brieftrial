use std::path::Path;
use std::process::Command;

use crate::Error;

/// An isolated task container. Dropping it removes the container.
pub struct Container {
    id: String,
}

impl Container {
    /// Starts a container with no network. Only `workspace`, `socket_dir` and
    /// `agent_bin` are mounted from the host.
    pub fn start(workspace: &Path, socket_dir: &Path, agent_bin: &Path) -> Result<Self, Error> {
        ensure_image()?;
        let output = Command::new("docker")
            .args([
                "run",
                "-d",
                "--network",
                "none",
                "--read-only",
                "--tmpfs",
                "/tmp",
                "-v",
                &format!("{}:/work", workspace.display()),
                "-v",
                &format!("{}:/run/brieftrial", socket_dir.display()),
                "-v",
                &format!("{}:/agent:ro", agent_bin.display()),
                "-w",
                "/work",
                crate::IMAGE,
                "sleep",
                "infinity",
            ])
            .output()
            .map_err(|source| Error::Io {
                path: "docker".into(),
                source,
            })?;
        if !output.status.success() {
            return Err(Error::Docker(stderr(&output.stderr)));
        }
        let id = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if id.is_empty() {
            return Err(Error::Docker(
                "docker run returned no container id".to_owned(),
            ));
        }
        Ok(Self { id })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Runs `program` inside the container and returns its stdout.
    pub fn exec(&self, program: &[&str]) -> Result<String, Error> {
        let mut command = Command::new("docker");
        command.arg("exec").arg(&self.id).args(program);
        let output = command.output().map_err(|source| Error::Io {
            path: "docker".into(),
            source,
        })?;
        if !output.status.success() {
            return Err(Error::Docker(format!(
                "exec failed: {}",
                stderr(&output.stderr)
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn network_mode(&self) -> Result<String, Error> {
        let output = Command::new("docker")
            .args(["inspect", "-f", "{{.HostConfig.NetworkMode}}", &self.id])
            .output()
            .map_err(|source| Error::Io {
                path: "docker".into(),
                source,
            })?;
        if !output.status.success() {
            return Err(Error::Docker(stderr(&output.stderr)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        match Command::new("docker").args(["rm", "-f", &self.id]).output() {
            Ok(output) if output.status.success() => {}
            Ok(output) => eprintln!(
                "cannot remove container {}: {}",
                self.id,
                stderr(&output.stderr)
            ),
            Err(source) => eprintln!("cannot remove container {}: {source}", self.id),
        }
    }
}

/// Lists the filesystem visible inside `container`, including bind mounts.
pub fn list_visible_files(container: &Container) -> Result<Vec<String>, Error> {
    let mounts = container.exec(&["find", "/work", "/agent", "/run/brieftrial"])?;
    let root = container.exec(&["find", "/", "-xdev"])?;
    let mut paths: Vec<String> = mounts
        .lines()
        .chain(root.lines())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

fn ensure_image() -> Result<(), Error> {
    let inspect = Command::new("docker")
        .args(["image", "inspect", crate::IMAGE])
        .output()
        .map_err(|source| Error::Io {
            path: "docker".into(),
            source,
        })?;
    if inspect.status.success() {
        return Ok(());
    }
    let pull = Command::new("docker")
        .args(["pull", crate::IMAGE])
        .output()
        .map_err(|source| Error::Io {
            path: "docker".into(),
            source,
        })?;
    if !pull.status.success() {
        return Err(Error::Docker(format!(
            "image {} is not available: {}",
            crate::IMAGE,
            stderr(&pull.stderr)
        )));
    }
    Ok(())
}

fn stderr(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}
