use crate::error::{Error, Result};
use crate::review_sessions::presentation::ReviewList;
use clap::{Args, Subcommand};

#[derive(Args)]
pub(super) struct ReviewsArgs {
    #[command(subcommand)]
    action: Option<Action>,
}

impl ReviewsArgs {
    pub(super) fn run(self) -> Result<()> {
        let server = super::wiring::registry()?.answering()?.into_iter().next();
        let reviews = match &server {
            Some(server) => server.reviews()?,
            None => vec![],
        };
        if let Some(Action::Close { review }) = self.action {
            let row = reviews
                .iter()
                .find(|s| s.label() == review)
                .ok_or_else(|| {
                    Error::msg(format!(
                        "no open review '{review}'. Run farol reviews to list them."
                    ))
                })?;
            if let Some(server) = server {
                server.close_review(&row.id)?;
            }
            println!("Closed {review}.");
            return Ok(());
        }
        let base_url = server.map(|s| s.url()).unwrap_or_default();
        print!(
            "{}",
            ReviewList {
                base_url: &base_url,
                rows: &reviews
            }
        );
        Ok(())
    }
}

#[derive(Subcommand)]
enum Action {
    /// Close one review, identified by repo/alias.
    Close { review: String },
}
