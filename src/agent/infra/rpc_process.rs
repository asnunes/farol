use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub(super) struct RpcProcess {
    process: Child,
    output: BufReader<UnixStream>,
    client_requests: ClientRequests,
}
impl RpcProcess {
    pub(super) fn start(
        command: &mut Command,
        client_requests: ClientRequests,
    ) -> io::Result<Self> {
        let (read, write) = UnixStream::pair()?;
        read.set_read_timeout(Some(Duration::from_secs(15)))?;
        let process = command
            .stdin(Stdio::piped())
            .stdout(OwnedFd::from(write))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            process,
            output: BufReader::new(read),
            client_requests,
        })
    }
    pub(super) fn begin_turn(&self) -> io::Result<()> {
        self.output.get_ref().set_read_timeout(None)
    }
    pub(super) fn request(&mut self, id: u8, method: &str, params: Value) -> io::Result<()> {
        self.write(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
    }

    pub(super) fn write(&mut self, frame: Value) -> io::Result<()> {
        let input = self.process.stdin.as_mut().expect("child stdin is piped");
        serde_json::to_writer(&mut *input, &frame)?;
        input.write_all(b"\n")?;
        input.flush()
    }

    pub(super) fn read(&mut self) -> io::Result<Value> {
        loop {
            let mut line = String::new();
            if self.output.read_line(&mut line)? == 0 {
                return Err(io::Error::other("Agent disconnected"));
            }
            let frame: Value = serde_json::from_str(&line)?;
            if frame.get("method").is_none() || frame.get("id").is_none() {
                return Ok(frame);
            }
            // No permission UI or client tools were advertised. Never grant a
            // permission on behalf of the reviewer.
            let id = &frame["id"];
            let reply = match self.client_requests {
                ClientRequests::Acp if frame["method"] == "session/request_permission" => {
                    json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}})
                }
                _ => {
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unsupported client method"}})
                }
            };
            self.write(reply)?;
        }
    }

    pub(super) fn result(&mut self, id: u8) -> io::Result<Value> {
        loop {
            let frame = self.read()?;
            if frame["id"] == id {
                return frame
                    .get("result")
                    .cloned()
                    .ok_or_else(|| io::Error::other("Agent request refused"));
            }
        }
    }
}

impl Drop for RpcProcess {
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

pub(super) enum ClientRequests {
    Acp,
    Codex,
}
