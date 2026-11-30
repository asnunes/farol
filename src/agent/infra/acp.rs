use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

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
    fn send(&self, text: &str) -> Result<(), AgentError> {
        self.native.send(text)
    }
    fn resume_answer(&self) -> Option<Box<dyn AnswerTurn>> {
        let connection = Connection::resume(self.executable, &self.session, &self.root).ok()?;
        Some(Box::new(connection))
    }
}

struct Connection {
    process: Child,
    output: BufReader<UnixStream>,
    version: u64,
    session: String,
}

impl Connection {
    fn resume(executable: &str, session: &str, root: &Path) -> io::Result<Self> {
        let (read, write) = UnixStream::pair()?;
        read.set_read_timeout(Some(Duration::from_secs(15)))?;
        let process = Command::new(executable)
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(OwnedFd::from(write))
            .stderr(Stdio::null())
            .spawn()?;
        let mut connection = Self {
            process,
            output: BufReader::new(read),
            version: 0,
            session: session.into(),
        };
        let info = json!({"name":"farol","version":env!("CARGO_PKG_VERSION")});
        connection.request(1, "initialize", json!({"protocolVersion":2,"info":info,"capabilities":{},"clientInfo":info,"clientCapabilities":{}}))?;
        let init = connection.result(1)?;
        connection.version = init["protocolVersion"].as_u64().unwrap_or_default();
        let method = match connection.version {
            1 if init["agentCapabilities"]["loadSession"] == true => "session/load",
            2 => "session/resume",
            _ => return Err(io::Error::other("session resume unavailable")),
        };
        connection.request(
            2,
            method,
            json!({"sessionId":session,"cwd":root,"mcpServers":[]}),
        )?;
        connection.result(2)?;
        connection.output.get_ref().set_read_timeout(None)?;
        Ok(connection)
    }

    fn request(&mut self, id: u8, method: &str, params: Value) -> io::Result<()> {
        self.write(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
    }

    fn write(&mut self, frame: Value) -> io::Result<()> {
        let input = self.process.stdin.as_mut().expect("ACP stdin is piped");
        serde_json::to_writer(&mut *input, &frame)?;
        input.write_all(b"\n")?;
        input.flush()
    }

    fn read(&mut self) -> io::Result<Value> {
        loop {
            let mut line = String::new();
            if self.output.read_line(&mut line)? == 0 {
                return Err(io::Error::other("ACP disconnected"));
            }
            let frame: Value = serde_json::from_str(&line)?;
            if frame.get("method").is_none() || frame.get("id").is_none() {
                return Ok(frame);
            }
            // No permission UI or client tools were advertised. Never grant a
            // permission on behalf of the reviewer.
            let id = &frame["id"];
            let reply = if frame["method"] == "session/request_permission" {
                json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}})
            } else {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unsupported client method"}})
            };
            self.write(reply)?;
        }
    }

    fn result(&mut self, id: u8) -> io::Result<Value> {
        loop {
            let frame = self.read()?;
            if frame["id"] == id {
                return frame
                    .get("result")
                    .cloned()
                    .ok_or_else(|| io::Error::other("ACP request refused"));
            }
        }
    }
}

impl AnswerTurn for Connection {
    fn answer(mut self: Box<Self>, text: &str) -> io::Result<String> {
        self.request(
            3,
            "session/prompt",
            json!({"sessionId":self.session,"prompt":[{"type":"text","text":text}]}),
        )?;
        let mut turn = Answer::default();
        loop {
            let frame = self.read()?;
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

impl Drop for Connection {
    fn drop(&mut self) {
        // Closing stdin lets the adapter shut down the native process it owns.
        drop(self.process.stdin.take());
        for _ in 0..20 {
            if self.process.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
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
