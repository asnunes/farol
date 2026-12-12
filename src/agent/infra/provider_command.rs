use crate::agent::domain::Provider;
use crate::error::{Error, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

impl Provider {
    pub(super) fn cli_command(&self, cwd: &Path) -> Result<Command> {
        let mut cmd = Command::new(self.cli_executable().ok_or_else(|| {
            Error::msg(format!(
                "Cannot find the executable for {}. Check the provider configuration.",
                self.label
            ))
        })?);
        cmd.current_dir(cwd).envs(&self.env);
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

    pub(super) fn login_output(&self, args: &[&str]) -> Option<std::process::Output> {
        let cwd = tempfile::tempdir().ok()?;
        let mut cmd = self.cli_command(cwd.path()).ok()?;
        let mut child = cmd
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;
        wait_for(&mut child, Duration::from_secs(5)).ok()??;
        child.wait_with_output().ok()
    }

    pub(super) fn cli_executable(&self) -> Option<PathBuf> {
        let path = self
            .executable
            .as_deref()
            .unwrap_or_else(|| Path::new(self.harness.executable()));
        let search = self.env.get("PATH").map(std::ffi::OsString::from);
        executable(path, search)
    }
}

pub(super) fn executable(path: &Path, search: Option<std::ffi::OsString>) -> Option<PathBuf> {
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
    let search = search.or_else(|| std::env::var_os("PATH"))?;
    std::env::split_paths(&search)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(path))
        .find(|p| usable(p))
}

pub(super) fn wait_for(child: &mut Child, limit: Duration) -> std::io::Result<Option<ExitStatus>> {
    let start = Instant::now();
    loop {
        if let Some(done) = child.try_wait()? {
            return Ok(Some(done));
        }
        if start.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
