use super::direct::{output, parse_models};
use crate::agent::domain::{Model, ModelOptions};
use crate::error::{Error, Result};
use serde_json::{Value, json};
use std::{process::Command, time::Duration};

pub(super) fn run(cmd: &mut Command, options: &ModelOptions, prompt: &str) -> Result<String> {
    cmd.args(["-p", "--no-session-persistence", "--output-format", "json"]);
    if let Some(model) = &options.model {
        cmd.args(["--model", model]);
    }
    if let Some(effort) = &options.effort {
        cmd.args(["--effort", effort]);
    }
    let raw = output(cmd, prompt, None)?;
    let value: Value = serde_json::from_slice(&raw)?;
    if value["is_error"] == true {
        return Err(Error::msg("Claude Code reported an unsuccessful turn."));
    }
    value["result"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::msg("Claude Code did not return a text result."))
}
pub(super) fn models(cmd: &mut Command) -> Result<Vec<Model>> {
    let input =
        json!({"type":"control_request","request_id":"farol","request":{"subtype":"initialize"}})
            .to_string()
            + "\n";
    let raw = output(
        cmd.args([
            "-p",
            "--no-session-persistence",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ]),
        &input,
        Some(Duration::from_secs(20)),
    )?;
    let models = raw
        .split(|b| *b == b'\n')
        .filter_map(|l| serde_json::from_slice::<Value>(l).ok())
        .find_map(|v| v.pointer("/response/response/models").cloned())
        .unwrap_or_default();
    Ok(parse_models(
        &models,
        "value",
        "displayName",
        "supportedEffortLevels",
    ))
}
