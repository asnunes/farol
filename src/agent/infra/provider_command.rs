use crate::agent::domain::Provider;
use crate::error::{Error, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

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

    pub(super) fn cli_executable(&self) -> Option<PathBuf> {
        let path = self
            .executable
            .as_deref()
            .unwrap_or_else(|| Path::new(self.harness.executable()));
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
        let search = self
            .env
            .get("PATH")
            .map(std::ffi::OsString::from)
            .or_else(|| std::env::var_os("PATH"))?;
        std::env::split_paths(&search)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(path))
            .find(|p| usable(p))
    }
}
