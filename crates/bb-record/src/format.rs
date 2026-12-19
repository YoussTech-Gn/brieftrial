use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;

/// One stored recording: every exchange captured for a run, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub format: String,
    pub version: u32,
    pub exchanges: Vec<Exchange>,
}

impl Recording {
    pub fn new() -> Self {
        Self {
            format: crate::FORMAT.to_owned(),
            version: crate::VERSION,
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
/// `tool_links` is stored with the request. Each entry names one tool call and,
/// when the result has arrived, the result that belongs to that call. The link
/// is by call id, not by the order results appear in `messages`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub model: String,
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
