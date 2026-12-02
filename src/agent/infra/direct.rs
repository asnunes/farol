use crate::agent::domain::{Harness, Model, ModelOptions, Provider, ProviderRuntime};
use crate::error::{Error, Result};
use serde_json::Value;
use std::io::{Read, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct DirectProviders;

impl ProviderRuntime for DirectProviders {
    fn available(&self, p: &Provider) -> bool {
        executable(p).is_some()
    }

    fn inspect(&self, p: &Provider) -> Result<Vec<Model>> {
        let mut cmd = command(p)?;
        let cwd = tempfile::tempdir()?;
        cmd.current_dir(cwd.path());
        let models = match p.harness {
            Harness::Codex => super::codex_app_server::models(&mut cmd)?,
            Harness::ClaudeCode => super::claude_cli::models(&mut cmd)?,
        };
        if models.is_empty() {
            return Err(Error::msg(
                "The CLI did not report a model catalog. Use its default or enter a model ID.",
            ));
        }
        Ok(models)
    }

    fn run(
        &self,
        p: &Provider,
        options: &ModelOptions,
        root: &Path,
        prompt: &str,
    ) -> Result<String> {
        let mut cmd = command(p)?;
        cmd.current_dir(root);
        match p.harness {
            Harness::ClaudeCode => super::claude_cli::run(&mut cmd, options, prompt),
            Harness::Codex => super::codex_app_server::run(&mut cmd, options, root, prompt),
        }
    }
}

pub(super) fn parse_models(rows: &Value, id: &str, label: &str, efforts: &str) -> Vec<Model> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            if v["visibility"] == "hide" {
                return None;
            }
            let key = v[id].as_str()?;
            Some(Model {
                provider_default: id == "value" && key == "default",
                id: key.into(),
                label: v[label].as_str().unwrap_or(key).into(),
                efforts: v[efforts]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.as_str().or_else(|| e["effort"].as_str()))
                    .map(str::to_owned)
                    .collect(),
            })
        })
        .collect()
}

fn executable(p: &Provider) -> Option<PathBuf> {
    let path = p
        .executable
        .as_deref()
        .unwrap_or_else(|| Path::new(p.harness.executable()));
    let usable = |file: &Path| {
        file.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if path.is_absolute() {
        return usable(path).then(|| path.to_owned());
    }
    if path.components().count() != 1 {
        return None;
    }
    let search = p
        .env
        .get("PATH")
        .map(std::ffi::OsString::from)
        .or_else(|| std::env::var_os("PATH"))?;
    std::env::split_paths(&search)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(path))
        .find(|p| usable(p))
}

fn command(p: &Provider) -> Result<Command> {
    let mut cmd = Command::new(executable(p).ok_or_else(|| {
        Error::msg(format!(
            "Cannot find the executable for {}. Check the provider configuration.",
            p.label
        ))
    })?);
    cmd.envs(&p.env);
    for key in [
        "CODEX_THREAD_ID",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_MESSAGING_SOCKET",
        "CLAUDE_CODE_MESSAGING_TOKEN",
    ] {
        cmd.env_remove(key);
    }
    Ok(cmd)
}

pub(super) fn output(cmd: &mut Command, input: &str, timeout: Option<Duration>) -> Result<Vec<u8>> {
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
        let start = Instant::now();
        loop {
            if let Some(done) = child.try_wait()? {
                break done;
            }
            if start.elapsed() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::msg(
                    "Model discovery timed out. Check the CLI and refresh.",
                ));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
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
