use super::rpc_process::{ClientRequests, RpcProcess};
use crate::agent::domain::{Login, Model, ModelOptions, Provider, ProviderRuntime, ProviderTurn};
use crate::error::{Error, Result};
use serde_json::{Value, json};

use std::{collections::HashMap, path::Path, process::Command};

/// Own a fresh thread inside this process. Only its accepted turn supplies text
/// to the review, even if Codex streams work from child agents as well.
pub struct CodexAppServer;

impl ProviderRuntime for CodexAppServer {
    fn cli_available(&self, provider: &Provider) -> bool {
        provider.cli_executable().is_some()
    }

    fn login(&self, provider: &Provider) -> Login {
        let Some(output) = provider.login_output(&["login", "status"]) else {
            return Login::Unknown;
        };
        let message = String::from_utf8_lossy(&output.stderr);
        if output.status.success() && message.contains("Logged in") {
            return Login::SignedIn;
        }
        if message.contains("Not logged in") {
            return Login::SignedOut;
        }
        Login::Unknown
    }

    fn discover_models(&self, provider: &Provider) -> Result<Vec<Model>> {
        let cwd = tempfile::tempdir()?;
        let mut cmd = provider.cli_command(cwd.path())?;
        let mut rpc = Self::connect(&mut cmd)?;
        rpc.request(2, "config/read", json!({}))?;
        let config = rpc.result(2)?;
        let config = &config["config"];
        let mut cursor = Value::Null;
        let mut models = Vec::new();
        let mut default = None;
        loop {
            rpc.request(3, "model/list", json!({"cursor":cursor}))?;
            let page = rpc.result(3)?;
            for row in page["data"].as_array().into_iter().flatten() {
                let Some(id) = row["model"].as_str() else {
                    continue;
                };
                let label = row["displayName"].as_str().unwrap_or(id);
                let efforts: Vec<String> = row["supportedReasoningEfforts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e["reasoningEffort"].as_str().map(str::to_owned))
                    .collect();
                if config["model"]
                    .as_str()
                    .map_or_else(|| row["isDefault"] == true, |chosen| chosen == id)
                {
                    default = Some(Model {
                        provider_default: true,
                        id: "default".into(),
                        label: "Provider default".into(),
                        resolved_label: Some(label.into()),
                        default_effort: config["model_reasoning_effort"]
                            .as_str()
                            .or_else(|| row["defaultReasoningEffort"].as_str())
                            .map(str::to_owned),
                        efforts: efforts.clone(),
                    });
                }
                models.push(Model {
                    provider_default: false,
                    id: id.into(),
                    label: label.into(),
                    resolved_label: None,
                    default_effort: None,
                    efforts,
                });
            }
            cursor = page["nextCursor"].clone();
            if cursor.as_str().is_none_or(str::is_empty) {
                break;
            }
        }
        models.extend(default);
        Ok(models)
    }
}

impl ProviderTurn for CodexAppServer {
    fn run(
        &self,
        provider: &Provider,
        options: &ModelOptions,
        root: &Path,
        prompt: &str,
    ) -> Result<String> {
        let mut cmd = provider.cli_command(root)?;
        let mut rpc = Self::connect(&mut cmd)?;
        let mut start = json!({"cwd":root,"ephemeral":true});
        if let Some(model) = options.model() {
            start["model"] = json!(model);
        }
        rpc.request(2, "thread/start", start)?;
        let session = rpc.result(2)?;
        let thread = session
            .pointer("/thread/id")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::msg("Codex did not open a thread."))?;
        let mut input = json!({"threadId":thread,"input":[{"type":"text","text":prompt}]});
        if let Some(effort) = options.effort() {
            input["effort"] = json!(effort);
        }
        rpc.request(3, "turn/start", input)?;
        rpc.begin_turn()?;
        let mut accepted = None;
        let mut text = HashMap::<String, String>::new();
        let mut completed = HashMap::<String, bool>::new();
        loop {
            let frame = rpc.read()?;
            if frame["id"] == 3 {
                accepted = Some(
                    frame
                        .pointer("/result/turn/id")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            Error::msg(
                                "Codex refused the turn. Check the provider and selected model.",
                            )
                        })?
                        .to_owned(),
                );
            }
            let params = &frame["params"];
            if params["threadId"] == thread {
                match frame["method"].as_str() {
                    Some("item/completed") if params["item"]["type"] == "agentMessage" => {
                        if let (Some(id), Some(body)) =
                            (params["turnId"].as_str(), params["item"]["text"].as_str())
                        {
                            text.insert(id.into(), body.into());
                        }
                    }
                    Some("turn/completed") => {
                        if let Some(id) = params["turn"]["id"].as_str() {
                            completed.insert(id.into(), params["turn"]["status"] == "completed");
                        }
                    }
                    _ => {}
                }
            }
            if let Some(id) = &accepted
                && let Some(success) = completed.get(id)
            {
                if !success {
                    return Err(Error::msg("Codex ended the turn without completing it."));
                }
                return Ok(text.remove(id).unwrap_or_default());
            }
        }
    }
}

impl CodexAppServer {
    fn connect(cmd: &mut Command) -> Result<RpcProcess> {
        let mut rpc = RpcProcess::start(
            cmd.args(["app-server", "--listen", "stdio://"]),
            ClientRequests::Codex,
        )?;
        rpc.request(1,"initialize",json!({"clientInfo":{"name":"farol","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
        rpc.result(1)?;
        rpc.write(json!({"jsonrpc":"2.0","method":"initialized"}))?;
        Ok(rpc)
    }
}
