//! Serving the review in a browser.

use clap::Args;

use super::ScopeFlags;
use crate::error::Result;
use crate::review_sessions::{
    application::OpenOptions,
    domain::{OpenRequest, SessionConfig},
};
use crate::shared::paths::Workspace;

#[derive(Args)]
pub(super) struct OpenArgs {
    /// Base ref. Defaults to main, then master.
    base: Option<String>,
    /// Head ref. Defaults to the branch you are on.
    head: Option<String>,
    #[command(flatten)]
    scope: ScopeFlags,
    /// Use this port when starting the shared server (default 4600).
    #[arg(long)]
    initial_port: Option<u16>,
    /// A memorable kebab-case alias within this repository.
    #[arg(long)]
    name: Option<String>,
    /// Do not open a browser on macOS. Linux always prints the URL only.
    #[arg(long, conflicts_with = "open")]
    no_open: bool,
    /// Open a browser on macOS, overriding the saved preference.
    #[arg(long)]
    open: bool,
    /// Do not watch the repository for changes.
    #[arg(long)]
    no_watch: bool,
    /// Review your own branch: the agent may change the code, and nothing is
    /// offered for the pull request. Remembered for the branch.
    #[arg(long, conflicts_with = "peer_review")]
    self_review: bool,
    /// Review somebody else's pull request: the agent is told not to touch
    /// the code, and threads can become pending comments. Remembered for the
    /// branch.
    #[arg(long)]
    peer_review: bool,
    /// Hold the terminal instead of going into the background. What the
    /// detached server runs as, and how to watch one that will not start.
    #[arg(long)]
    foreground: bool,
}

impl OpenArgs {
    pub(super) fn run(self) -> Result<()> {
        let request = OpenRequest {
            root: Workspace::here()?.root().canonicalize()?,
            name: self.name.clone(),
            mode: self.mode(),
            config: self.session(),
        };
        let options = OpenOptions {
            foreground: self.foreground,
            initial_port: self.initial_port,
            open: self.open,
            no_open: self.no_open,
        };
        let Some(opened) = super::wiring::open_review()?.execute(request, options)? else {
            return Ok(());
        };
        if let Some(port) = opened.ignored_port {
            eprintln!(
                "warning: ignored --initial-port {port}; Farol is already listening on {}.",
                opened.port
            );
        }
        println!("farol is reading at {}", opened.review.url(opened.port));
        Ok(())
    }

    fn mode(&self) -> Option<crate::comments::domain::ReviewMode> {
        use crate::comments::domain::ReviewMode;
        match (self.self_review, self.peer_review) {
            (true, _) => Some(ReviewMode::SelfReview),
            (_, true) => Some(ReviewMode::PeerReview),
            _ => None,
        }
    }

    fn session(&self) -> SessionConfig {
        SessionConfig {
            scope: self
                .scope
                .with_base(self.base.clone())
                .request(self.head.clone()),
            watch: !self.no_watch,
            agent: super::wiring::agent_here(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::detach;
    use clap::Parser;

    /// `serve` on its own, so these can ask about the arguments without going
    /// through the whole command surface.
    #[derive(Parser)]
    struct Serve {
        #[command(flatten)]
        args: OpenArgs,
    }

    fn args(extra: &[&str]) -> OpenArgs {
        Serve::try_parse_from(["farol"].into_iter().chain(extra.iter().copied()))
            .expect("serve should parse")
            .args
    }

    #[test]
    fn explicit_browser_flags_override_the_saved_preference() {
        for saved in [true, false] {
            let mut config = crate::config::domain::Config::default();
            config
                .set(
                    crate::config::domain::SettingKey::parse("open_browser").unwrap(),
                    crate::config::domain::SettingValue::Boolean(saved),
                )
                .unwrap();
            for (flags, expected) in [
                (vec![], saved),
                (vec!["--open"], true),
                (vec!["--no-open"], false),
            ] {
                let args = args(&flags);
                assert_eq!(config.should_open(args.open, args.no_open), expected);
            }
        }
        assert!(Serve::try_parse_from(["farol", "--open", "--no-open"]).is_err());
    }

    #[test]
    fn the_flag_the_detached_server_is_started_with_is_one_serve_accepts() {
        // `detach` appends this string to the command line. If the two ever
        // disagree, every detached start fails at the moment it is needed.
        assert!(args(&[detach::FOREGROUND]).foreground);
    }

    #[test]
    fn a_new_invocation_carries_its_own_scope_and_watch_preference() {
        let config = args(&["develop", "HEAD", "--direct", "--no-watch"]).session();
        assert_eq!(config.scope.base.as_deref(), Some("develop"));
        assert_eq!(config.scope.head.as_deref(), Some("HEAD"));
        assert!(config.scope.direct);
        assert!(!config.watch);
        assert!(args(&[]).session().watch);
    }
}
