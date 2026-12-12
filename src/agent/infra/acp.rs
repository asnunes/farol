use super::rpc_process::{ClientRequests, RpcProcess};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::agent::domain::{AgentChannel, AgentError, AnswerTurn};

/// Resumes the session that opened this review. Native delivery remains
/// available until the first byte of the actual question is submitted.
pub struct AcpChannel {
    native: Arc<dyn AgentChannel>,
    executable: &'static str,
    session: String,
    root: PathBuf,
}

impl AcpChannel {
    pub fn new(
        native: Arc<dyn AgentChannel>,
        executable: &'static str,
        session: String,
        root: PathBuf,
    ) -> Self {
        Self {
            native,
            executable,
            session,
            root,
        }
    }
}

impl AgentChannel for AcpChannel {
    fn harness(&self) -> &'static str {
        self.native.harness()
    }
    fn has_route(&self) -> bool {
        self.native.has_route()
            || super::provider_command::executable(Path::new(self.executable), None).is_some()
    }
    fn send(&self, text: &str) -> Result<(), AgentError> {
        self.native.send(text)
    }
    fn resume_answer(&self) -> Option<Box<dyn AnswerTurn>> {
        let connection = Connection::resume(self.executable, &self.session, &self.root).ok()?;
        Some(Box::new(connection))
    }
}

struct Connection {
    rpc: RpcProcess,
    version: u64,
    session: String,
}

impl Connection {
    fn resume(executable: &str, session: &str, root: &Path) -> io::Result<Self> {
        let rpc = RpcProcess::start(
            Command::new(executable).current_dir(root),
            ClientRequests::Acp,
        )?;
        let mut connection = Self {
            rpc,
            version: 0,
            session: session.into(),
        };
        let info = json!({"name":"farol","version":env!("CARGO_PKG_VERSION")});
        connection.rpc.request(1, "initialize", json!({"protocolVersion":2,"info":info,"capabilities":{},"clientInfo":info,"clientCapabilities":{}}))?;
        let init = connection.rpc.result(1)?;
        connection.version = init["protocolVersion"].as_u64().unwrap_or_default();
        let method = match connection.version {
            1 if init["agentCapabilities"]["loadSession"] == true => "session/load",
            2 => "session/resume",
            _ => return Err(io::Error::other("session resume unavailable")),
        };
        connection.rpc.request(
            2,
            method,
            json!({"sessionId":session,"cwd":root,"mcpServers":[]}),
        )?;
        connection.rpc.result(2)?;
        connection.rpc.begin_turn()?;
        Ok(connection)
    }
}

impl AnswerTurn for Connection {
    fn answer(mut self: Box<Self>, text: &str) -> io::Result<String> {
        self.rpc.request(
            3,
            "session/prompt",
            json!({"sessionId":self.session,"prompt":[{"type":"text","text":text}]}),
        )?;
        let mut turn = Answer::default();
        loop {
            let frame = self.rpc.read()?;
            if frame["id"] == 3 {
                let result = frame
                    .get("result")
                    .ok_or_else(|| io::Error::other("prompt refused"))?;
                if self.version == 1 {
                    return turn.finish(&result["stopReason"]);
                }
                turn.accepted = Some(
                    result["messageId"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("missing prompt ID"))?
                        .into(),
                );
            }
            if frame["method"] == "session/update" && frame["params"]["sessionId"] == self.session {
                turn.update(&frame["params"]["update"], self.version)?;
            }
            // The prompt response and the session updates are independent streams:
            // even the terminal idle event can arrive before the acknowledgement.
            if let (Some(accepted), Some(user)) = (&turn.accepted, &turn.user) {
                if accepted != user {
                    return Err(io::Error::other("turn belongs to a different prompt"));
                }
                if let Some(reason) = turn.stop.take() {
                    return turn.finish(&reason);
                }
            }
        }
    }
}

#[derive(Default)]
struct Answer {
    accepted: Option<String>,
    user: Option<String>,
    message: Option<String>,
    text: String,
    stop: Option<Value>,
}

impl Answer {
    fn update(&mut self, update: &Value, version: u64) -> io::Result<()> {
        match update["sessionUpdate"].as_str() {
            Some("user_message") if version == 2 => {
                let id = update["messageId"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("missing user message ID"))?;
                if self.user.as_deref().is_some_and(|prev| prev != id) {
                    return Err(io::Error::other(
                        "another prompt was inserted during this turn",
                    ));
                }
                self.user = Some(id.into());
            }
            Some("agent_message" | "agent_message_chunk")
                if version == 1 || self.user.is_some() =>
            {
                let id = update["messageId"].as_str();
                if self.message.as_deref() != id {
                    self.message = id.map(str::to_owned);
                    self.text.clear();
                }
                let content = &update["content"];
                if let Some(blocks) = content.as_array() {
                    self.text.clear();
                    for block in blocks {
                        self.append(block);
                    }
                } else {
                    self.append(content);
                }
            }
            Some("state_update") if self.user.is_some() && update["state"] == "idle" => {
                self.stop = Some(update["stopReason"].clone());
            }
            _ => {}
        }
        Ok(())
    }

    fn append(&mut self, block: &Value) {
        if block["type"] == "text"
            && let Some(text) = block["text"].as_str()
        {
            self.text.push_str(text);
        }
    }

    fn finish(self, reason: &Value) -> io::Result<String> {
        if !reason.is_null() && reason != "end_turn" {
            return Err(io::Error::other("turn did not complete normally"));
        }
        Ok(self.text)
    }
}
