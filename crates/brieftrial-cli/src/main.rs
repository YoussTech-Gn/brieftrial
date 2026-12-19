mod text;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use brieftrial_record::{
    AgentConfiguration, GenerationParameters, Message, Recorder, Request, Response, ToolCall,
    ToolDefinition,
};
use brieftrial_replay::Replay;
use brieftrial_report::{Condition, Outcome, Report, RunRecord, StableResult, content_hash};
use brieftrial_runner::{ModelResponse, ScriptedModel, Task, protocol, run_task};
use serde::Deserialize;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let Some(command) = args.first() else {
        return Err(format!("{}\n{}", text::MISSING_COMMAND, text::USAGE));
    };
    match command.as_str() {
        "run" => cmd_run(&args[1..]),
        "replay" => cmd_replay(&args[1..]),
        "compare" => cmd_compare(&args[1..]),
        other => Err(format!("{}\n{}", text::unknown_command(other), text::USAGE)),
    }
}

fn cmd_run(args: &[String]) -> Result<(), String> {
    let flags = Flags::parse(
        args,
        &[
            "task",
            "condition",
            "out",
            "script",
            "task-revision",
            "model",
        ],
    )?;
    let task_dir = flags.require("task")?;
    let condition = parse_condition(&flags.require("condition")?)?;
    let out_dir = PathBuf::from(flags.require("out")?);
    let revision = task_revision(flags.get("task-revision"), Path::new(&task_dir))?;
    if let Some(model) = flags.get("model") {
        if model != text::SCRIPTED_MODEL {
            return Err(text::live_model_refused(&model));
        }
    }

    let fixture = Fixture::load(Path::new(&task_dir), condition)?;
    let script_path = flags
        .get("script")
        .map(PathBuf::from)
        .unwrap_or_else(|| default_script(Path::new(&task_dir)));
    let responses = load_script(&script_path)?;

    fs::create_dir_all(&out_dir)
        .map_err(|error| text::cannot_write(&out_dir.display().to_string(), &error.to_string()))?;
    let work = tempfile_dir()?;
    copy_dir(&fixture.workspace, &work)?;

    let agent = build_agent()?;
    let started = rfc3339_now();
    let start = SystemTime::now();
    let mut model = ScriptedModel::new(responses);
    let outcome = run_task(
        &Task {
            workspace: work.clone(),
            context: fixture.context.clone(),
            prompt: fixture.prompt.clone(),
            model_name: text::SCRIPTED_MODEL.to_owned(),
            agent_bin: agent,
            verifier: Some(fixture.verifier.clone()),
        },
        &mut model,
    )
    .map_err(|error| error.to_string())?;
    let wall_time_ms = start.elapsed().map(|d| d.as_millis() as u64).unwrap_or(0);
    let finished = rfc3339_now();

    let recording_path = out_dir.join("recording.json");
    let mut recorder = Recorder::create(&recording_path);
    let tools = recorded_tools();
    let configuration = AgentConfiguration {
        tools: tools.iter().map(|tool| tool.name.clone()).collect(),
        turn_limit: 0,
        wall_clock_timeout_ms: 0,
        model: text::SCRIPTED_MODEL.to_owned(),
        generation_parameters: GenerationParameters::new(),
    };
    recorder
        .set_run(
            text::SCRIPTED_MODEL,
            GenerationParameters::new(),
            configuration,
        )
        .map_err(|error| error.to_string())?;

    let requests = model.requests();
    if requests.len() != outcome.requests.len() {
        return Err("scripted model request count does not match the run".to_owned());
    }
    // Responses are consumed in order. Rebuild each exchange from the request
    // the agent sent and the response the scripted model returned for it.
    let script = load_script(&script_path)?;
    if script.len() < requests.len() {
        return Err(text::script_empty(&script_path.display().to_string()));
    }
    for (request, response) in requests.iter().zip(script.iter()) {
        recorder
            .record(to_record_request(request)?, to_record_response(response))
            .map_err(|error| error.to_string())?;
    }
    recorder
        .set_final_patch(outcome.patch.clone())
        .map_err(|error| error.to_string())?;

    let outcome_kind = verification_outcome(outcome.verification.as_ref())?;
    let recording_bytes = fs::read(&recording_path).map_err(|error| {
        text::cannot_read(&recording_path.display().to_string(), &error.to_string())
    })?;
    let report = Report {
        stable: StableResult::new(
            revision,
            condition,
            content_hash(fixture.context.as_bytes()),
            content_hash(&recording_bytes),
            outcome_kind,
        )
        .map_err(|error| error.to_string())?,
        run: RunRecord {
            wall_time_ms,
            input_tokens: 0,
            output_tokens: 0,
            spend_micro_usd: 0,
            started_at: started,
            finished_at: finished,
            harness_version: env!("CARGO_PKG_VERSION").to_owned(),
        },
    };
    write_report(&out_dir.join("report.json"), &report)?;
    let _ = fs::remove_dir_all(&work);

    println!("{}", text::RUN_HEADER);
    println!("recording: {}", recording_path.display());
    println!("outcome: {}", outcome_name(outcome_kind));
    println!("stable hash: {}", report.stable_hash());
    Ok(())
}

fn cmd_replay(args: &[String]) -> Result<(), String> {
    let flags = Flags::parse(
        args,
        &["recording", "task", "condition", "out", "task-revision"],
    )?;
    let recording_path = PathBuf::from(flags.require("recording")?);
    let task_dir = flags.require("task")?;
    let condition = parse_condition(&flags.require("condition")?)?;
    let out_dir = PathBuf::from(flags.require("out")?);
    let revision = task_revision(flags.get("task-revision"), Path::new(&task_dir))?;
    let fixture = Fixture::load(Path::new(&task_dir), condition)?;

    let started = rfc3339_now();
    let start = SystemTime::now();
    let recording = brieftrial_record::load(&recording_path).map_err(|error| error.to_string())?;
    let mut replay = Replay::new(recording.clone()).map_err(|error| error.to_string())?;

    let tools = if let Some(first) = recording.exchanges.first() {
        first.request.tools.clone()
    } else {
        recorded_tools()
    };
    let mut messages = vec![Message::User {
        content: fixture.prompt.clone(),
    }];
    for _ in 0..recording.exchanges.len() {
        let mut request = Request::new(
            recording.model.clone(),
            fixture.context.clone(),
            messages.clone(),
            tools.clone(),
        )
        .map_err(|error| error.to_string())?;
        request.generation_parameters = recording.generation_parameters.clone();
        let served = replay.serve(&request).map_err(|error| error.to_string())?;
        messages.push(Message::Assistant {
            content: served.response.content.clone(),
            tool_calls: served.response.tool_calls.clone(),
        });
        for result in &served.tool_results {
            messages.push(Message::Tool {
                call_id: result.call_id.to_owned(),
                content: result.content.to_owned(),
            });
        }
    }
    if replay.remaining() != 0 {
        return Err(text::replay_turns_left(replay.remaining()));
    }

    let snapshot = tempfile_dir()?;
    copy_dir(&fixture.workspace, &snapshot)?;
    let verification =
        brieftrial_runner::apply_and_verify(&snapshot, &recording.final_patch, &fixture.verifier)
            .map_err(|error| error.to_string())?;
    let _ = fs::remove_dir_all(&snapshot);
    let outcome_kind = verification_outcome(Some(&verification))?;

    let recording_bytes = fs::read(&recording_path).map_err(|error| {
        text::cannot_read(&recording_path.display().to_string(), &error.to_string())
    })?;
    let wall_time_ms = start.elapsed().map(|d| d.as_millis() as u64).unwrap_or(0);
    let report = Report {
        stable: StableResult::new(
            revision,
            condition,
            content_hash(fixture.context.as_bytes()),
            content_hash(&recording_bytes),
            outcome_kind,
        )
        .map_err(|error| error.to_string())?,
        run: RunRecord {
            wall_time_ms,
            input_tokens: 0,
            output_tokens: 0,
            spend_micro_usd: 0,
            started_at: started,
            finished_at: rfc3339_now(),
            harness_version: env!("CARGO_PKG_VERSION").to_owned(),
        },
    };
    fs::create_dir_all(&out_dir)
        .map_err(|error| text::cannot_write(&out_dir.display().to_string(), &error.to_string()))?;
    write_report(&out_dir.join("report.json"), &report)?;
    println!("outcome: {}", outcome_name(outcome_kind));
    println!("stable hash: {}", report.stable_hash());
    Ok(())
}

fn cmd_compare(args: &[String]) -> Result<(), String> {
    if args.len() != 2 {
        return Err(format!("compare needs two report files\n{}", text::USAGE));
    }
    let left = read_report(Path::new(&args[0]))?;
    let right = read_report(Path::new(&args[1]))?;
    let left_hash = left.stable_hash();
    let right_hash = right.stable_hash();
    println!(
        "{}",
        text::compare_line(&left_hash, &right_hash, left_hash == right_hash)
    );
    Ok(())
}

struct Fixture {
    workspace: PathBuf,
    prompt: String,
    context: String,
    verifier: PathBuf,
}

impl Fixture {
    fn load(task: &Path, condition: Condition) -> Result<Self, String> {
        let workspace = task.join("workspace");
        let prompt_path = task.join("prompt.md");
        let verifier = task.join("verifier").join("run.sh");
        if !workspace.is_dir() {
            return Err(text::task_missing(
                &task.display().to_string(),
                "workspace/",
            ));
        }
        let prompt = read_to_string(&prompt_path)?;
        let context = match condition {
            Condition::Baseline => read_to_string(&task.join("context").join("full.md"))?,
            Condition::Edited => read_to_string(&task.join("context").join("edited.md"))?,
            Condition::None => String::new(),
        };
        if !verifier.is_file() {
            return Err(text::task_missing(
                &task.display().to_string(),
                "verifier/run.sh",
            ));
        }
        Ok(Self {
            workspace,
            prompt,
            context,
            verifier,
        })
    }
}

#[derive(Deserialize)]
struct ScriptResponse {
    content: Option<String>,
    tool_calls: Vec<ScriptCall>,
}

#[derive(Deserialize)]
struct ScriptCall {
    id: String,
    name: String,
    arguments: serde_json::Value,
}

fn load_script(path: &Path) -> Result<Vec<ModelResponse>, String> {
    let raw = read_to_string(path)?;
    let parsed: Vec<ScriptResponse> = serde_json::from_str(&raw)
        .map_err(|error| text::cannot_read(&path.display().to_string(), &error.to_string()))?;
    if parsed.is_empty() {
        return Err(text::script_empty(&path.display().to_string()));
    }
    Ok(parsed
        .into_iter()
        .map(|response| ModelResponse {
            content: response.content,
            tool_calls: response
                .tool_calls
                .into_iter()
                .map(|call| protocol::ToolCall {
                    id: call.id,
                    name: call.name,
                    arguments: call.arguments,
                })
                .collect(),
        })
        .collect())
}

fn default_script(task: &Path) -> PathBuf {
    let beside = task.join("script.json");
    if beside.is_file() {
        return beside;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/001.json")
}

fn recorded_tools() -> Vec<ToolDefinition> {
    protocol::task_tools()
        .into_iter()
        .map(|tool| ToolDefinition {
            name: tool.name,
            description: tool.description,
            parameters: serde_json::json!({}),
        })
        .collect()
}

fn to_record_request(request: &protocol::ModelRequest) -> Result<Request, String> {
    let messages = request
        .messages
        .iter()
        .map(|message| match message {
            protocol::Message::User { content } => Message::User {
                content: content.clone(),
            },
            protocol::Message::Assistant {
                content,
                tool_calls,
            } => Message::Assistant {
                content: content.clone(),
                tool_calls: tool_calls
                    .iter()
                    .map(|call| ToolCall {
                        id: call.id.clone(),
                        name: call.name.clone(),
                        arguments: call.arguments.clone(),
                    })
                    .collect(),
            },
            protocol::Message::Tool { call_id, content } => Message::Tool {
                call_id: call_id.clone(),
                content: content.clone(),
            },
        })
        .collect();
    let tools = request
        .tools
        .iter()
        .map(|tool| ToolDefinition {
            name: tool.name.clone(),
            description: tool.description.clone(),
            parameters: serde_json::json!({}),
        })
        .collect();
    Request::new(
        request.model.clone(),
        request.context.clone(),
        messages,
        tools,
    )
    .map_err(|error| error.to_string())
}

fn to_record_response(response: &ModelResponse) -> Response {
    Response {
        content: response.content.clone(),
        tool_calls: response
            .tool_calls
            .iter()
            .map(|call| ToolCall {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: call.arguments.clone(),
            })
            .collect(),
    }
}

fn verification_outcome(
    verification: Option<&brieftrial_runner::Verification>,
) -> Result<Outcome, String> {
    let Some(verification) = verification else {
        return Ok(Outcome::Error);
    };
    match verification.exit_code {
        0 => Ok(Outcome::Pass),
        1 => Ok(Outcome::Fail),
        _ => Ok(Outcome::Error),
    }
}

fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Pass => "pass",
        Outcome::Fail => "fail",
        Outcome::Error => "error",
    }
}

fn parse_condition(value: &str) -> Result<Condition, String> {
    match value {
        "baseline" => Ok(Condition::Baseline),
        "edited" => Ok(Condition::Edited),
        "none" => Ok(Condition::None),
        other => Err(text::bad_condition(other)),
    }
}

/// The contract defines the task revision as the commit of the task fixture.
/// Using the repository HEAD instead would change the stable hash after any
/// unrelated commit, so an old recording could no longer reproduce its result.
fn task_revision(given: Option<String>, task: &Path) -> Result<String, String> {
    if let Some(value) = given {
        if value.is_empty() {
            return Err(text::TASK_REVISION_UNKNOWN.to_owned());
        }
        return Ok(value);
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(task)
        .args(["log", "-1", "--format=%H", "--", "."])
        .output()
        .map_err(|_| text::TASK_REVISION_UNKNOWN.to_owned())?;
    if !output.status.success() {
        return Err(text::TASK_REVISION_UNKNOWN.to_owned());
    }
    let revision = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if revision.is_empty() {
        return Err(text::TASK_REVISION_UNKNOWN.to_owned());
    }
    Ok(revision)
}

fn write_report(path: &Path, report: &Report) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(report).map_err(|error| error.to_string())?;
    fs::write(path, bytes)
        .map_err(|error| text::cannot_write(&path.display().to_string(), &error.to_string()))
}

fn read_report(path: &Path) -> Result<Report, String> {
    let bytes = fs::read(path)
        .map_err(|error| text::cannot_read(&path.display().to_string(), &error.to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| text::cannot_read(&path.display().to_string(), &error.to_string()))
}

fn read_to_string(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|error| text::cannot_read(&path.display().to_string(), &error.to_string()))
}

fn build_agent() -> Result<PathBuf, String> {
    if let Ok(path) = env::var("BRIEFTRIAL_AGENT_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(text::cannot_read(
            &path.display().to_string(),
            "BRIEFTRIAL_AGENT_BIN is not a file",
        ));
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../runner/Cargo.toml");
    let status = Command::new("cargo")
        .args([
            "build",
            "--manifest-path",
            manifest
                .to_str()
                .ok_or("runner manifest path is not UTF-8")?,
            "--bin",
            "agent",
            "--target",
            "x86_64-unknown-linux-musl",
        ])
        .status()
        .map_err(|error| format!("cannot build the agent binary: {error}"))?;
    if !status.success() {
        return Err("agent binary failed to build".to_owned());
    }
    Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../runner/target/x86_64-unknown-linux-musl/debug/agent"))
}

fn tempfile_dir() -> Result<PathBuf, String> {
    let path = env::temp_dir().join(format!(
        "brieftrial-cli-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&path)
        .map_err(|error| text::cannot_write(&path.display().to_string(), &error.to_string()))?;
    Ok(path)
}

fn copy_dir(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|error| {
        text::cannot_write(&destination.display().to_string(), &error.to_string())
    })?;
    let entries = fs::read_dir(source)
        .map_err(|error| text::cannot_read(&source.display().to_string(), &error.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            text::cannot_read(&source.display().to_string(), &error.to_string())
        })?;
        if entry.file_name() == ".git" {
            continue;
        }
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| text::cannot_read(&from.display().to_string(), &error.to_string()))?;
        if file_type.is_dir() {
            copy_dir(&from, &to)?;
        } else if file_type.is_file() {
            fs::copy(&from, &to).map_err(|error| {
                text::cannot_write(&to.display().to_string(), &error.to_string())
            })?;
        }
    }
    Ok(())
}

fn rfc3339_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86400;
    let tod = secs % 86400;
    let (year, month, day) = civil_from_days(days as i64);
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;
    let second = tod % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Days since Unix epoch to a civil date. Source: Howard Hinnant, chrono-Compatible Low-Level Date Algorithms.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

struct Flags {
    values: Vec<(String, String)>,
}

impl Flags {
    fn parse(args: &[String], allowed: &[&str]) -> Result<Self, String> {
        let mut values = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            let Some(name) = arg.strip_prefix("--") else {
                return Err(format!("unexpected argument {arg}\n{}", text::USAGE));
            };
            if !allowed.contains(&name) {
                return Err(text::unknown_flag(arg));
            }
            i += 1;
            let Some(value) = args.get(i) else {
                return Err(text::missing_flag(arg));
            };
            values.push((name.to_owned(), value.clone()));
            i += 1;
        }
        Ok(Self { values })
    }

    fn get(&self, name: &str) -> Option<String> {
        self.values
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    fn require(&self, name: &str) -> Result<String, String> {
        self.get(name)
            .ok_or_else(|| text::missing_flag(&format!("--{name}")))
    }
}
