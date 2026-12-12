use crate::error::Result;
use crate::review_sessions::presentation::ReviewList;
use clap::{Args, Subcommand};

#[derive(Args)]
pub(super) struct ReviewsArgs {
    #[command(subcommand)]
    action: Option<Action>,
}

impl ReviewsArgs {
    pub(super) fn run(self) -> Result<()> {
        match self.action {
            Some(Action::Close { review }) => {
                super::wiring::close_review()?.execute(&review)?;
                println!("Closed {review}.");
            }
            None => {
                let rows = super::wiring::list_reviews()?.execute()?;
                print!("{}", ReviewList { rows: &rows });
            }
        }
        Ok(())
    }
}

#[derive(Subcommand)]
enum Action {
    /// Close one review, identified by repo/alias.
    Close { review: String },
}
