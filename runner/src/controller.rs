use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::Error;
use crate::container::{Container, list_visible_files};
use crate::model::Model;
use crate::protocol::{ModelRequest, ModelResponse};

/// Files the host gives the runner. The verifier is not part of this input.
pub struct Task {
    pub workspace: PathBuf,
    pub context: String,
    pub prompt: String,
    pub model_name: String,
    pub agent_bin: PathBuf,
    /// Hidden verifier, run after the patch is applied to a clean snapshot.
    /// `None` leaves verification to the caller.
    pub verifier: Option<PathBuf>,
}

pub struct RunOutcome {
    pub visible_files: Vec<String>,
    pub requests: Vec<ModelRequest>,
    /// Unified diff of the agent's changes against the snapshot.
    pub patch: String,
    pub verification: Option<crate::verify::Verification>,
}

/// Copies the task workspace into `destination`. Git history and the verifier
/// are not copied: the agent must not recover a later fix from `.git`.
pub fn prepare_workspace(source: &Path, destination: &Path) -> Result<(), Error> {
    copy_dir(source, destination)
}

/// Runs the agent in an isolated container. The model is called only on the host.
///
/// After the agent stops, its changes are copied out as a patch, applied to a
/// clean copy of the snapshot, and, when a verifier is given, checked there
/// with no network.
pub fn run_task(task: &Task, model: &mut dyn Model) -> Result<RunOutcome, Error> {
    strip_git_history(&task.workspace)?;
    write_task_inputs(task)?;
    let snapshot = Snapshot::capture(&task.workspace)?;

    let socket_dir = SocketDir::create()?;
    let socket_path = socket_dir.path.join("controller.sock");
    let listener = UnixListener::bind(&socket_path).map_err(|source| Error::Io {
        path: socket_path.clone(),
        source,
    })?;
    fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o777)).map_err(|source| {
        Error::Io {
            path: socket_path.clone(),
            source,
        }
    })?;

    let container = Container::start(&task.workspace, &socket_dir.path, &task.agent_bin)?;
    let visible_files = list_visible_files(&container)?;

    let (request_tx, request_rx) = mpsc::channel::<ModelRequest>();
    let (response_tx, response_rx) = mpsc::channel::<Result<ModelResponse, String>>();
    let server = thread::spawn(move || serve(listener, request_tx, response_rx));

    let agent_id = container.id().to_owned();
    let agent = thread::spawn(move || CommandExec::run_agent(&agent_id));

    let mut requests = Vec::new();
    let mut model_error = None;
    loop {
        match request_rx.recv_timeout(Duration::from_secs(30)) {
            Ok(request) => {
                if let Err(detail) = check_request(task, &request) {
                    model_error = Some(detail);
                    if response_tx
                        .send(Err("request rejected".to_owned()))
                        .is_err()
                    {
                        break;
                    }
                    break;
                }
                match model.respond(&request) {
                    Ok(response) => {
                        requests.push(request);
                        if response_tx.send(Ok(response)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let detail = error.to_string();
                        model_error = Some(detail.clone());
                        if response_tx.send(Err(detail)).is_err() {
                            break;
                        }
                        break;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                model_error = Some("agent did not send a model request".to_owned());
                break;
            }
        }
    }

    if model_error.is_some() {
        // Removing the container ends a stuck agent so the join below cannot hang.
        drop(container);
    }

    let agent_output = agent
        .join()
        .map_err(|_| Error::Protocol("agent thread panicked".to_owned()))??;
    let server_result = server
        .join()
        .map_err(|_| Error::Protocol("controller thread panicked".to_owned()))?;

    if let Some(detail) = model_error {
        return Err(Error::Protocol(detail));
    }
    server_result?;
    if !agent_output.status.success() {
        return Err(Error::Docker(format!(
            "agent exited with {}: {}",
            agent_output.status,
            String::from_utf8_lossy(&agent_output.stderr).trim()
        )));
    }

    let patch = snapshot.patch_against(&task.workspace)?;
    let verification = match &task.verifier {
        Some(verifier) => Some(crate::verify::apply_and_verify(
            snapshot.path(),
            &patch,
            verifier,
        )?),
        None => None,
    };

    Ok(RunOutcome {
        visible_files,
        requests,
        patch,
        verification,
    })
}

fn check_request(task: &Task, request: &ModelRequest) -> Result<(), String> {
    if request.model != task.model_name {
        return Err("agent request changed the model".to_owned());
    }
    if request.context != task.context {
        return Err("agent request changed the context".to_owned());
    }
    match request.messages.first() {
        Some(crate::protocol::Message::User { content }) if content == &task.prompt => Ok(()),
        _ => Err("agent request changed the task prompt".to_owned()),
    }
}

fn serve(
    listener: UnixListener,
    request_tx: mpsc::Sender<ModelRequest>,
    response_rx: mpsc::Receiver<Result<ModelResponse, String>>,
) -> Result<(), Error> {
    let (stream, _) = listener.accept().map_err(|source| Error::Io {
        path: "controller.sock".into(),
        source,
    })?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|source| Error::Io {
        path: "controller.sock".into(),
        source,
    })?);
    let mut writer = stream;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).map_err(|source| Error::Io {
            path: "controller.sock".into(),
            source,
        })?;
        if read == 0 {
            return Ok(());
        }
        let request: ModelRequest = serde_json::from_str(line.trim())?;
        request_tx.send(request).map_err(|_| {
            Error::Protocol("controller stopped before the model answered".to_owned())
        })?;
        let response = response_rx.recv().map_err(|_| {
            Error::Protocol("model answer did not arrive before the controller stopped".to_owned())
        })?;
        match response {
            Ok(response) => {
                let mut encoded = serde_json::to_string(&response)?;
                encoded.push('\n');
                writer
                    .write_all(encoded.as_bytes())
                    .map_err(|source| Error::Io {
                        path: "controller.sock".into(),
                        source,
                    })?;
            }
            Err(detail) => return Err(Error::Protocol(detail)),
        }
    }
}

fn write_task_inputs(task: &Task) -> Result<(), Error> {
    write_file(&task.workspace.join("context.txt"), &task.context)?;
    write_file(&task.workspace.join("prompt.txt"), &task.prompt)?;
    write_file(&task.workspace.join("model.txt"), &task.model_name)?;
    Ok(())
}

fn write_file(path: &Path, contents: &str) -> Result<(), Error> {
    fs::write(path, contents).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

struct SocketDir {
    path: PathBuf,
}

impl SocketDir {
    fn create() -> Result<Self, Error> {
        let path = std::env::temp_dir().join(format!(
            "brieftrial-runner-{}-{}",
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
        Ok(Self { path })
    }
}

impl Drop for SocketDir {
    fn drop(&mut self) {
        if let Err(source) = fs::remove_dir_all(&self.path) {
            eprintln!("cannot remove {}: {source}", self.path.display());
        }
    }
}

struct CommandExec;

impl CommandExec {
    fn run_agent(id: &str) -> Result<std::process::Output, Error> {
        std::process::Command::new("docker")
            .args(["exec", id, "/agent"])
            .output()
            .map_err(|source| Error::Io {
                path: "docker".into(),
                source,
            })
    }
}

fn copy_dir(source: &Path, destination: &Path) -> Result<(), Error> {
    fs::create_dir_all(destination).map_err(|source_error| Error::Io {
        path: destination.to_path_buf(),
        source: source_error,
    })?;
    let entries = fs::read_dir(source).map_err(|source_error| Error::Io {
        path: source.to_path_buf(),
        source: source_error,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source_error| Error::Io {
            path: source.to_path_buf(),
            source: source_error,
        })?;
        if entry.file_name() == ".git" {
            continue;
        }
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type().map_err(|source_error| Error::Io {
            path: from.clone(),
            source: source_error,
        })?;
        if file_type.is_dir() {
            copy_dir(&from, &to)?;
        } else if file_type.is_file() {
            fs::copy(&from, &to).map_err(|source_error| Error::Io {
                path: from,
                source: source_error,
            })?;
        } else {
            return Err(Error::Task(format!(
                "{} is not a regular file or directory",
                from.display()
            )));
        }
    }
    Ok(())
}

fn strip_git_history(workspace: &Path) -> Result<(), Error> {
    let git = workspace.join(".git");
    if git.is_dir() {
        fs::remove_dir_all(&git).map_err(|source| Error::Io { path: git, source })?;
    } else if git.is_file() {
        fs::remove_file(&git).map_err(|source| Error::Io { path: git, source })?;
    }
    Ok(())
}

/// A copy of the workspace taken before the agent runs.
struct Snapshot {
    dir: SocketDir,
}

impl Snapshot {
    fn capture(workspace: &Path) -> Result<Self, Error> {
        let dir = SocketDir::create()?;
        copy_dir(workspace, &dir.path)?;
        Ok(Self { dir })
    }

    fn path(&self) -> &Path {
        &self.dir.path
    }

    fn patch_against(&self, workspace: &Path) -> Result<String, Error> {
        crate::verify::diff(self.path(), workspace)
    }
}
