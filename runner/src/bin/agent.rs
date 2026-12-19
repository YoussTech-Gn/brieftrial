//! Agent process that runs inside the isolated container.
//!
//! It reaches the model only through the host controller socket. Tool calls run
//! against `/work`, which is the only writable task directory.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Component, Path, PathBuf};

use brieftrial_runner::protocol::{Message, ModelRequest, ModelResponse, ToolCall, task_tools};

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let context = fs::read_to_string("/work/context.txt").map_err(|error| error.to_string())?;
    let prompt = fs::read_to_string("/work/prompt.txt").map_err(|error| error.to_string())?;
    let model = fs::read_to_string("/work/model.txt")
        .map_err(|error| error.to_string())?
        .trim()
        .to_owned();

    let stream = UnixStream::connect("/run/brieftrial/controller.sock")
        .map_err(|error| format!("cannot reach the host controller: {error}"))?;
    let mut reader = BufReader::new(
        stream
            .try_clone()
            .map_err(|error| format!("cannot read from the host controller: {error}"))?,
    );
    let mut writer = stream;

    let mut messages = vec![Message::User { content: prompt }];
    loop {
        let request = ModelRequest {
            model: model.clone(),
            context: context.clone(),
            messages: messages.clone(),
            tools: task_tools(),
        };
        let mut encoded = serde_json::to_string(&request).map_err(|error| error.to_string())?;
        encoded.push('\n');
        writer
            .write_all(encoded.as_bytes())
            .map_err(|error| error.to_string())?;

        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        if line.is_empty() {
            return Err("host controller closed the connection".to_owned());
        }
        let response: ModelResponse =
            serde_json::from_str(line.trim()).map_err(|error| error.to_string())?;
        messages.push(Message::Assistant {
            content: response.content.clone(),
            tool_calls: response.tool_calls.clone(),
        });
        if response.tool_calls.is_empty() {
            return Ok(());
        }
        for call in response.tool_calls {
            let result = execute(&call)?;
            messages.push(Message::Tool {
                call_id: call.id,
                content: result,
            });
        }
    }
}

fn execute(call: &ToolCall) -> Result<String, String> {
    match call.name.as_str() {
        "read_file" => {
            let path = workspace_path(call)?;
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
        }
        "write_file" => {
            let path = workspace_path(call)?;
            let content = call
                .arguments
                .get("content")
                .and_then(|value| value.as_str())
                .ok_or_else(|| "write_file needs a string content".to_owned())?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            fs::write(&path, content).map_err(|error| error.to_string())?;
            Ok("written".to_owned())
        }
        "list_files" => {
            let mut files = Vec::new();
            collect(Path::new("/work"), &mut files)?;
            files.sort();
            Ok(files.join("\n"))
        }
        other => Err(format!("unknown tool {other}")),
    }
}

fn workspace_path(call: &ToolCall) -> Result<PathBuf, String> {
    let raw = call
        .arguments
        .get("path")
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("{} needs a string path", call.name))?;
    let relative = Path::new(raw);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!("path {raw} is outside the task workspace"));
    }
    Ok(Path::new("/work").join(relative))
}

fn collect(dir: &Path, files: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else {
            files.push(path.display().to_string());
        }
    }
    Ok(())
}
