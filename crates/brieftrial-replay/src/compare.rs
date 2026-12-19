use std::fmt;

use brieftrial_record::{GenerationParameters, Message, Request, ToolLink};

use crate::error::Mismatch;

/// Request fields that decide a match, in the order they are checked.
///
/// Generation parameters sit between model and context, as in the contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Model,
    GenerationParameters,
    Context,
    Messages,
    Tools,
    ToolCallArguments,
    ToolResult,
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Field::Model => "model",
            Field::GenerationParameters => "generation parameters",
            Field::Context => "context",
            Field::Messages => "messages",
            Field::Tools => "tools",
            Field::ToolCallArguments => "tool-call arguments",
            Field::ToolResult => "tool result",
        })
    }
}

/// A message as compared under the `messages` field. Tool-call arguments and
/// tool results are left out: they have their own fields, and naming them
/// separately is the point of the contract.
#[derive(PartialEq)]
enum Shape<'a> {
    System(&'a str),
    User(&'a str),
    Assistant {
        content: Option<&'a str>,
        calls: Vec<(&'a str, &'a str)>,
    },
    /// A run of consecutive results, as a sorted set of call ids. Tools can
    /// finish in any order, so the arrival order inside one run carries no
    /// meaning; the link by call id does.
    Results(Vec<&'a str>),
}

fn shapes(messages: &[Message]) -> Vec<(usize, Shape<'_>)> {
    let mut out: Vec<(usize, Shape<'_>)> = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        match message {
            Message::System { content } => out.push((at, Shape::System(content))),
            Message::User { content } => out.push((at, Shape::User(content))),
            Message::Assistant {
                content,
                tool_calls,
            } => out.push((
                at,
                Shape::Assistant {
                    content: content.as_deref(),
                    calls: tool_calls
                        .iter()
                        .map(|c| (c.id.as_str(), c.name.as_str()))
                        .collect(),
                },
            )),
            Message::Tool { call_id, .. } => {
                if let Some((_, Shape::Results(ids))) = out.last_mut()
                    && matches!(messages[at - 1], Message::Tool { .. })
                {
                    ids.push(call_id);
                    ids.sort_unstable();
                } else {
                    out.push((at, Shape::Results(vec![call_id])));
                }
            }
        }
    }
    out
}

/// The first parameter name, in sorted order, whose value differs, is added or
/// is missing. Values are compared as JSON, so `1` and `1.0` differ.
fn first_parameter_difference<'a>(
    recorded: &'a GenerationParameters,
    incoming: &'a GenerationParameters,
) -> Option<&'a str> {
    recorded
        .keys()
        .chain(incoming.keys())
        .filter(|key| recorded.get(*key) != incoming.get(*key))
        .map(String::as_str)
        .min()
}

fn link_of<'r>(req: &'r Request, id: &str) -> Option<&'r ToolLink> {
    req.tool_links.iter().find(|l| l.call_id == id)
}

/// Compares an incoming request with the recorded one for `turn`.
///
/// Both requests must already be validated, so their `tool_links` follow their
/// messages.
pub(crate) fn first_difference(
    turn: usize,
    recorded: &Request,
    incoming: &Request,
) -> Option<Mismatch> {
    let stop = |field: Field, location: String| {
        Some(Mismatch {
            turn,
            field,
            location,
        })
    };

    if recorded.model != incoming.model {
        return stop(Field::Model, "model".to_owned());
    }
    if let Some(name) = first_parameter_difference(
        &recorded.generation_parameters,
        &incoming.generation_parameters,
    ) {
        return stop(
            Field::GenerationParameters,
            format!("generation_parameters.{name}"),
        );
    }
    if recorded.context != incoming.context {
        return stop(Field::Context, "context".to_owned());
    }

    let (a, b) = (shapes(&recorded.messages), shapes(&incoming.messages));
    for (x, y) in a.iter().zip(&b) {
        if x.1 != y.1 {
            return stop(Field::Messages, format!("messages[{}]", x.0));
        }
    }
    if a.len() != b.len() {
        let at = a.len().min(b.len());
        let index = a.get(at).or(b.get(at)).map_or(0, |s| s.0);
        return stop(
            Field::Messages,
            format!("messages[{index}]: message count differs"),
        );
    }

    if recorded.tools != incoming.tools {
        let index = recorded
            .tools
            .iter()
            .zip(&incoming.tools)
            .position(|(x, y)| x != y)
            .unwrap_or_else(|| recorded.tools.len().min(incoming.tools.len()));
        return stop(Field::Tools, format!("tools[{index}]"));
    }

    // Equal shapes mean both requests name the same calls, so a missing link
    // can only come from an inconsistent request; report it rather than skip it.
    for want in &recorded.tool_links {
        let Some(got) = link_of(incoming, &want.call_id) else {
            return stop(
                Field::Messages,
                format!("call {} has no link", want.call_id),
            );
        };
        if want.arguments != got.arguments {
            return stop(Field::ToolCallArguments, format!("call {}", want.call_id));
        }
    }
    for want in &recorded.tool_links {
        let Some(got) = link_of(incoming, &want.call_id) else {
            return stop(
                Field::Messages,
                format!("call {} has no link", want.call_id),
            );
        };
        if want.result != got.result {
            return stop(Field::ToolResult, format!("call {}", want.call_id));
        }
    }
    None
}
