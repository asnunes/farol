use crate::config::domain::ConfigRepository;
use crate::error::{Error, Result};
use crate::review_sessions::domain::{
    OpenRequest, ReviewHost, ReviewInfo, ReviewLauncher, ReviewRegistry, SessionError,
};
use std::sync::Arc;

pub struct OpenReview {
    registry: Arc<dyn ReviewRegistry>,
    launcher: Arc<dyn ReviewLauncher>,
    config: Arc<dyn ConfigRepository>,
}

impl OpenReview {
    pub fn new(
        registry: Arc<dyn ReviewRegistry>,
        launcher: Arc<dyn ReviewLauncher>,
        config: Arc<dyn ConfigRepository>,
    ) -> Self {
        Self {
            registry,
            launcher,
            config,
        }
    }

    pub fn execute(
        &self,
        request: OpenRequest,
        options: OpenOptions,
    ) -> Result<Option<OpenedReview>> {
        let browser = self
            .config
            .read()?
            .should_open(options.open, options.no_open);
        if let Some(server) = self.registry.primary()? {
            return self
                .reuse(server.as_ref(), &request, options.initial_port, browser)
                .map(Some);
        }
        if !options.foreground {
            let server = self.launcher.detached()?;
            let review = server
                .reviews()?
                .into_iter()
                .find(|r| r.root == request.root)
                .ok_or(SessionError::Closed)?;
            // The child announces the URL and opens the browser in its own process.
            return Ok(Some(OpenedReview {
                review,
                port: server.port(),
                ignored_port: None,
            }));
        }
        match self
            .launcher
            .foreground(request.clone(), options.initial_port, browser)
        {
            Err(error @ Error::Listen { port, .. }) => {
                let Some(server) = self
                    .registry
                    .servers()?
                    .into_iter()
                    .find(|s| s.port() == port)
                else {
                    return Err(error);
                };
                self.reuse(server.as_ref(), &request, options.initial_port, browser)
                    .map(Some)
            }
            result => result.map(|_| None),
        }
    }

    fn reuse(
        &self,
        server: &dyn ReviewHost,
        request: &OpenRequest,
        initial_port: Option<u16>,
        browser: bool,
    ) -> Result<OpenedReview> {
        let port = server.port();
        let review = server.open_review(request)?;
        if browser {
            self.launcher.show(port, &review);
        }
        Ok(OpenedReview {
            review,
            port,
            ignored_port: initial_port.filter(|p| *p != port),
        })
    }
}

pub struct OpenOptions {
    pub foreground: bool,
    pub initial_port: Option<u16>,
    pub open: bool,
    pub no_open: bool,
}

pub struct OpenedReview {
    pub review: ReviewInfo,
    pub port: u16,
    pub ignored_port: Option<u16>,
}
