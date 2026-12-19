use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;

/// Named generation parameters sent with every model call in a run.
///
/// The map is open: a provider may add a parameter this crate does not know.
/// Keys are stored in order so two equal recordings serialize the same way.
pub type GenerationParameters = BTreeMap<String, Value>;

/// Agent configuration fixed for one run and identical across conditions.
///
/// The experiment contract names the tool set, turn limit, wall-clock timeout,
/// model and generation parameters. Those are the fields stored here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentConfiguration {
    pub tools: Vec<String>,
    pub turn_limit: u32,
    pub wall_clock_timeout_ms: u64,
    pub model: String,
    pub generation_parameters: GenerationParameters,
}

/// One stored recording: the run metadata and every exchange, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub format: String,
    pub version: u32,
    /// Model identifier for the run. Empty on a version-1 recording, which
    /// stored the model only on each request.
    pub model: String,
    pub generation_parameters: GenerationParameters,
    pub agent_configuration: AgentConfiguration,
    /// Unified diff of the agent's changes. Empty until the run finishes.
    pub final_patch: String,
    pub exchanges: Vec<Exchange>,
}

impl Recording {
    pub fn new() -> Self {
        Self {
            format: crate::FORMAT.to_owned(),
            version: crate::VERSION,
            model: String::new(),
            generation_parameters: GenerationParameters::new(),
            agent_configuration: AgentConfiguration::default(),
            final_patch: String::new(),
            exchanges: Vec::new(),
        }
    }
}

impl Default for Recording {
    fn default() -> Self {
        Self::new()
    }
}

/// One model call: the request that was sent and the response that came back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exchange {
    pub request: Request,
    pub response: Response,
}

/// The meaningful request fields named by the experiment contract.
///
/// A request matches when model, generation parameters, context text, messages,
/// tool definitions, tool-call arguments and the result linked to each call are
/// equal. `tool_links` is stored with the request. Each entry names one tool
/// call and, when the result has arrived, the result that belongs to that call.
/// The link is by call id, not by the order results appear in `messages`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub model: String,
    /// Generation parameters sent with this call. Absent on older recordings,
    /// which load as an empty map.
    #[serde(default)]
    pub generation_parameters: GenerationParameters,
    pub context: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDefinition>,
    pub tool_links: Vec<ToolLink>,
}

impl Request {
    /// Builds a request and fills `tool_links` from `messages`.
    pub fn new(
        model: impl Into<String>,
        context: impl Into<String>,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
    ) -> Result<Self, Error> {
        let mut request = Self {
            model: model.into(),
            generation_parameters: GenerationParameters::new(),
            context: context.into(),
            messages,
            tools,
            tool_links: Vec::new(),
        };
        request.tool_links = links_from_messages(&request.messages)?;
        request.validate()?;
        Ok(request)
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self.model.is_empty() {
            return Err(Error::InvalidRequest("model is empty".to_owned()));
        }
        let expected = links_from_messages(&self.messages)?;
        if self.tool_links != expected {
            return Err(Error::InvalidRequest(
                "stored tool links do not match the tool calls and results in the messages"
                    .to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Message {
    System {
        content: String,
    },
    User {
        content: String,
    },
    Assistant {
        content: Option<String>,
        tool_calls: Vec<ToolCall>,
    },
    Tool {
        call_id: String,
        content: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// The stored link between one tool call and the result returned for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolLink {
    pub call_id: String,
    pub name: String,
    pub arguments: Value,
    pub result: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

pub fn links_from_messages(messages: &[Message]) -> Result<Vec<ToolLink>, Error> {
    let mut links: Vec<ToolLink> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();

    for message in messages {
        match message {
            Message::Assistant { tool_calls, .. } => {
                for call in tool_calls {
                    if call.id.is_empty() {
                        return Err(Error::InvalidRequest("tool call id is empty".to_owned()));
                    }
                    if index.contains_key(&call.id) {
                        return Err(Error::InvalidRequest(format!(
                            "tool call id {} is used more than once",
                            call.id
                        )));
                    }
                    index.insert(call.id.clone(), links.len());
                    links.push(ToolLink {
                        call_id: call.id.clone(),
                        name: call.name.clone(),
                        arguments: call.arguments.clone(),
                        result: None,
                    });
                }
            }
            Message::Tool { call_id, content } => {
                let Some(&at) = index.get(call_id) else {
                    return Err(Error::InvalidRequest(format!(
                        "tool result names call {call_id}, which is not in this request"
                    )));
                };
                if links[at].result.is_some() {
                    return Err(Error::InvalidRequest(format!(
                        "tool call {call_id} already has a result"
                    )));
                }
                links[at].result = Some(content.clone());
            }
            Message::System { .. } | Message::User { .. } => {}
        }
    }

    Ok(links)
}
