use crate::agent::domain::{Login, Model, ModelOptions, Provider, ProviderRuntime, ProviderTurn};
use crate::error::{Error, Result};
use serde_json::{Value, json};
use std::{
    io::{Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

pub struct ClaudeCli;

impl ProviderRuntime for ClaudeCli {
    fn cli_available(&self, provider: &Provider) -> bool {
        provider.cli_executable().is_some()
    }

    fn login(&self, provider: &Provider) -> Login {
        let login = provider
            .login_output(&["auth", "status", "--json"])
            .and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok())
            .and_then(|value| value["loggedIn"].as_bool());
        match login {
            Some(true) => Login::SignedIn,
            Some(false) => Login::SignedOut,
            None => Login::Unknown,
        }
    }

    fn discover_models(&self, provider: &Provider) -> Result<Vec<Model>> {
        let cwd = tempfile::tempdir()?;
        let mut cmd = provider.cli_command(cwd.path())?;
        let input = ["initialize", "get_settings"]
            .map(|method| {
                json!({"type":"control_request","request_id":method,"request":{"subtype":method}})
                    .to_string()
            })
            .join("\n")
            + "\n";
        let raw = Self::output(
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
        Ok(Self::models_from_output(&raw))
    }
}

impl ProviderTurn for ClaudeCli {
    fn run(
        &self,
        provider: &Provider,
        options: &ModelOptions,
        root: &Path,
        prompt: &str,
    ) -> Result<String> {
        let mut cmd = provider.cli_command(root)?;
        cmd.args(["-p", "--no-session-persistence", "--output-format", "json"]);
        if let Some(model) = options.model() {
            cmd.args(["--model", model]);
        }
        if let Some(effort) = options.effort() {
            cmd.args(["--effort", effort]);
        }
        let raw = Self::output(&mut cmd, prompt, None)?;
        let value: Value = serde_json::from_slice(&raw)?;
        if value["is_error"] == true {
            return Err(Error::msg("Claude Code reported an unsuccessful turn."));
        }
        value["result"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::msg("Claude Code did not return a text result."))
    }
}

impl ClaudeCli {
    fn models_from_output(raw: &[u8]) -> Vec<Model> {
        let mut rows = Value::Null;
        let mut applied_model = None;
        let mut applied_effort = None;
        for frame in raw
            .split(|b| *b == b'\n')
            .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        {
            let response = &frame["response"]["response"];
            if let Some(models) = response.get("models") {
                rows = models.clone();
            }
            if let Some(applied) = response.get("applied") {
                applied_model = applied["model"].as_str().map(str::to_owned);
                applied_effort = applied["effort"].as_str().map(str::to_owned);
            }
        }
        let mut models = Self::parse_models(&rows);
        if let Some(default) = models.iter_mut().find(|m| m.provider_default) {
            let id = applied_model.as_deref().or_else(|| {
                rows.as_array()?.iter().find(|v| v["value"] == "default")?["resolvedModel"].as_str()
            });
            default.resolved_label = id.map(|id| {
                rows.as_array()
                    .into_iter()
                    .flatten()
                    .find(|v| {
                        v["value"] != "default" && (v["resolvedModel"] == id || v["value"] == id)
                    })
                    .and_then(|row| row["displayName"].as_str())
                    .unwrap_or(id)
                    .to_owned()
            });
            default.default_effort = applied_effort;
        }
        models
    }

    fn parse_models(rows: &Value) -> Vec<Model> {
        rows.as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let key = v["value"].as_str()?;
                Some(Model {
                    resolved_label: None,
                    default_effort: None,
                    provider_default: key == "default",
                    id: key.into(),
                    label: v["displayName"].as_str().unwrap_or(key).into(),
                    efforts: v["supportedEffortLevels"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                })
            })
            .collect()
    }

    fn output(cmd: &mut Command, input: &str, timeout: Option<Duration>) -> Result<Vec<u8>> {
        // Files let a verbose CLI finish without filling a pipe or mixing logs into its result.
        let mut stdin = tempfile::tempfile()?;
        stdin.write_all(input.as_bytes())?;
        stdin.rewind()?;
        let mut stdout = tempfile::tempfile()?;
        let mut child = cmd
            .stdin(stdin)
            .stdout(stdout.try_clone()?)
            .stderr(Stdio::null())
            .spawn()?;
        let status = if let Some(limit) = timeout {
            super::provider_command::wait_for(&mut child, limit)?.ok_or_else(|| {
                Error::msg("Model discovery timed out. Check the CLI and refresh.")
            })?
        } else {
            child.wait()?
        };
        if !status.success() {
            return Err(Error::msg(format!(
                "The provider exited with {status}. Check its installation and sign-in."
            )));
        }
        stdout.rewind()?;
        let mut raw = Vec::new();
        stdout.read_to_end(&mut raw)?;
        Ok(raw)
    }
}
