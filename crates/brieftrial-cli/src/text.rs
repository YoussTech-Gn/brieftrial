//! English text for the `brieftrial` command line. A translation replaces this file.

pub const USAGE: &str = "\
brieftrial run --task <dir> --condition <baseline|edited|none> --out <dir> [--script <file>] [--task-revision <id>] [--model scripted]
brieftrial replay --recording <file> --task <dir> --condition <baseline|edited|none> --out <dir> [--task-revision <id>]
brieftrial compare <left-report.json> <right-report.json>
";

pub const SCRIPTED_MODEL: &str = "scripted";

pub const RUN_HEADER: &str = "scripted fake model: no live model call";

pub const MISSING_COMMAND: &str = "missing command: expected run, replay or compare";

pub fn unknown_command(name: &str) -> String {
    format!("unknown command {name}: expected run, replay or compare")
}

pub fn missing_flag(flag: &str) -> String {
    format!("missing {flag}")
}

pub fn unknown_flag(flag: &str) -> String {
    format!("unknown flag {flag}")
}

pub fn bad_condition(value: &str) -> String {
    format!("condition {value} is not baseline, edited or none")
}

pub fn cannot_read(path: &str, detail: &str) -> String {
    format!("cannot read {path}: {detail}")
}

pub fn cannot_write(path: &str, detail: &str) -> String {
    format!("cannot write {path}: {detail}")
}

pub fn task_missing(path: &str, name: &str) -> String {
    format!("task {path} has no {name}")
}

pub fn script_empty(path: &str) -> String {
    format!("script {path} has no responses")
}

pub fn live_model_refused(name: &str) -> String {
    format!(
        "model {name} is refused: run uses the scripted fake model and makes no live model call"
    )
}

pub const TASK_REVISION_UNKNOWN: &str =
    "task revision is unknown: pass --task-revision or use a task directory committed to git";

pub fn replay_turns_left(remaining: usize) -> String {
    format!("replay finished with {remaining} recorded turn(s) unused")
}

pub fn compare_line(left: &str, right: &str, matched: bool) -> String {
    let verdict = if matched { "yes" } else { "no" };
    format!("left hash: {left}\nright hash: {right}\nstable results match: {verdict}")
}
