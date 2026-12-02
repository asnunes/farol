use super::direct::{output, parse_models};
use super::rpc_process::{ClientRequests, RpcProcess};
use crate::agent::domain::{Model, ModelOptions};
use crate::error::{Error, Result};
use serde_json::{Value, json};
use std::time::Duration;
use std::{collections::HashMap, path::Path, process::Command};

/// Own a fresh thread inside this process. Only its accepted turn supplies text
/// to the review, even if Codex streams work from child agents as well.
pub(super) fn run(
    cmd: &mut Command,
    options: &ModelOptions,
    root: &Path,
    prompt: &str,
) -> Result<String> {
    let mut rpc = RpcProcess::start(
        cmd.args(["app-server", "--listen", "stdio://"]),
        ClientRequests::Codex,
    )?;
    rpc.request(1,"initialize",json!({"clientInfo":{"name":"farol","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
    rpc.result(1)?;
    rpc.write(json!({"jsonrpc":"2.0","method":"initialized"}))?;
    let mut start = json!({"cwd":root,"ephemeral":true});
    if let Some(model) = &options.model {
        start["model"] = json!(model);
    }
    rpc.request(2, "thread/start", start)?;
    let session = rpc.result(2)?;
    let thread = session
        .pointer("/thread/id")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::msg("Codex did not open a thread."))?;
    let mut input = json!({"threadId":thread,"input":[{"type":"text","text":prompt}]});
    if let Some(effort) = &options.effort {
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
                        Error::msg("Codex refused the turn. Check the provider and selected model.")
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

pub(super) fn models(cmd: &mut Command) -> Result<Vec<Model>> {
    let raw = output(
        cmd.args(["debug", "models"]),
        "",
        Some(Duration::from_secs(20)),
    )?;
    let data: Value = serde_json::from_slice(&raw)?;
    Ok(parse_models(
        &data["models"],
        "slug",
        "display_name",
        "supported_reasoning_levels",
    ))
}
