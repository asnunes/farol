use crate::error::Result;
use crate::lenses::application::{CatalogChange, CatalogDraft};
use crate::lenses::domain::HighlightId;
use clap::Subcommand;

#[derive(Subcommand)]
pub(super) enum HighlightAction {
    List,
    Add {
        #[arg(long)]
        title: String,
        #[arg(long, allow_hyphen_values = true)]
        prompt: String,
        #[arg(long, action = clap::ArgAction::Set)]
        collapsed: bool,
    },
    Set {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        prompt: Option<String>,
        #[arg(long, action = clap::ArgAction::Set)]
        collapsed: Option<bool>,
    },
    Delete {
        id: String,
    },
}

impl HighlightAction {
    pub fn run(self) -> Result<()> {
        let cases = super::wiring::config_cases()?;
        let catalog = cases.list_lenses.execute()?;
        let change = match self {
            Self::List => {
                for highlight in catalog.highlights() {
                    println!(
                        "{} — {} ({})\n{}\n",
                        highlight.id,
                        highlight.title,
                        if highlight.collapsed {
                            "collapsed"
                        } else {
                            "expanded"
                        },
                        highlight.prompt
                    );
                }
                for problem in catalog.problems() {
                    eprintln!("{problem}");
                }
                return Ok(());
            }
            Self::Add {
                title,
                prompt,
                collapsed,
            } => CatalogChange::AddHighlight {
                title,
                prompt,
                collapsed,
            },
            Self::Set {
                id,
                title,
                prompt,
                collapsed,
            } => {
                cases
                    .set_highlight
                    .execute(
                        &HighlightId::parse(&id)?,
                        title.as_deref(),
                        prompt.as_deref(),
                        collapsed,
                    )?
                    .require_published()?;
                return Ok(());
            }

            Self::Delete { id } => CatalogChange::RemoveHighlight {
                id: HighlightId::parse(&id)?,
            },
        };
        let saved = cases.edit_catalog.execute(vec![CatalogDraft {
            key: "highlight".into(),
            change,
        }])?;
        if let Some(error) = saved.errors.values().next() {
            return Err(crate::error::Error::msg(error.clone()));
        }
        for id in saved.created.values() {
            println!("Created highlight '{id}'.");
        }
        saved.require_published()?;
        Ok(())
    }
}
