//! Lenses: what the session says about the change, so the reviewer can learn
//! it before the code.

use clap::Subcommand;

use super::{Ctx, ScopeArgs};
use crate::error::Result;
use crate::lenses::application::Aim;
use crate::lenses::domain::{LensGroup, LensId};
use crate::lenses::presentation::{CatalogReport, PendingReport};
use crate::map::domain::Slug;

#[derive(Subcommand)]
pub(super) enum LensAction {
    /// Select a global highlight and optionally add instructions for this lens.
    Select {
        lens: String,
        highlight: String,
        #[arg(long)]
        additional_prompt: Option<String>,
    },
    /// Remove a highlight selection from this lens.
    Unselect {
        lens: String,
        highlight: String,
    },
    /// Every lens, by group, with what each asks and whether it is on.
    List,
    /// Make a lens.
    Add {
        /// pr, block or file.
        #[arg(long)]
        group: String,
        #[arg(long)]
        title: String,
        /// What the session follows to write it. It can just name a skill.
        #[arg(long, allow_hyphen_values = true)]
        prompt: String,
    },
    /// Change a lens's title or prompt.
    Set {
        lens: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        prompt: Option<String>,
    },
    Enable {
        lens: String,
    },
    Disable {
        lens: String,
    },
    /// Remove a lens for good, one farol ships included.
    Delete {
        lens: String,
    },
    /// What the session still has to write: missing or outdated answers.
    Pending,
    /// What a lens says about its target.
    Show {
        lens: String,
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Keep what a lens said, after checking it still holds for the code as it is now.
    Keep {
        lens: String,
        #[arg(long)]
        instructions_version: String,
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Write what a lens says about its target, replacing what it said.
    Write {
        lens: String,
        #[command(flatten)]
        target: TargetArgs,
        /// JSON answer containing instructionsVersion, text, references, highlights and representedPaths.
        #[arg(long)]
        input: std::path::PathBuf,
    },
}

#[derive(clap::Args)]
pub(super) struct TargetArgs {
    /// The block, for a lens written per block.
    #[arg(long, conflicts_with = "file")]
    block: Option<String>,
    /// The file, for a lens written per file.
    #[arg(long)]
    file: Option<String>,
}

impl LensAction {
    fn selection(lens: &str, highlight: &str, additional: Option<Option<String>>) -> Result<()> {
        let cases = super::wiring::config_cases()?;
        cases
            .select_highlight
            .execute(
                &LensId::parse(lens)?,
                &crate::lenses::domain::HighlightId::parse(highlight)?,
                additional.is_some(),
                additional.flatten(),
            )?
            .require_published()?;
        Ok(())
    }

    /// The catalog belongs to the user, not to a repository, so those commands
    /// answer from anywhere; the answers need the review they are about.
    pub(super) fn run(self, scope: ScopeArgs) -> Result<()> {
        let catalog = || super::wiring::config_cases();
        let show = |c: crate::lenses::domain::LensCatalog| {
            print!("{}", CatalogReport(&c));
            Ok(())
        };
        match self {
            Self::Select {
                lens,
                highlight,
                additional_prompt,
            } => Self::selection(&lens, &highlight, Some(additional_prompt)),
            Self::Unselect { lens, highlight } => Self::selection(&lens, &highlight, None),
            Self::List => show(catalog()?.list_lenses.execute()?),
            Self::Add {
                group,
                title,
                prompt,
            } => {
                let group = LensGroup::parse(&group)?;
                show(catalog()?.add_lens.execute(&title, group, &prompt)?)
            }
            Self::Set {
                lens,
                title,
                prompt,
            } => show(catalog()?.update_lens.execute(
                &LensId::parse(&lens)?,
                title.as_deref(),
                prompt.as_deref(),
                None,
                None,
                None,
            )?),
            Self::Enable { lens } => show(catalog()?.enable_lens.execute(&LensId::parse(&lens)?)?),
            Self::Disable { lens } => {
                show(catalog()?.disable_lens.execute(&LensId::parse(&lens)?)?)
            }
            Self::Delete { lens } => show(catalog()?.delete_lens.execute(&LensId::parse(&lens)?)?),
            Self::Pending => {
                for root in super::wiring::check_skills()?
                    .execute(&catalog()?.list_lenses.execute()?.effective()?)?
                {
                    eprintln!(
                        "Installed Farol skill at {} is outdated. Run farol skill refresh. Already loaded sessions should follow the versions below.",
                        root.display()
                    );
                }
                let ctx = scope.open()?;
                print!("{}", PendingReport(&ctx.pending_answers.execute()?));
                Ok(())
            }
            Self::Show { lens, target } => {
                let ctx = scope.open()?;
                let aim = target.aim(&ctx)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &ctx.show_answer.execute(&LensId::parse(&lens)?, aim)?
                    )?
                );
                Ok(())
            }
            Self::Keep {
                lens,
                target,
                instructions_version,
            } => {
                let ctx = scope.open()?;
                let aim = target.aim(&ctx)?;
                let answer =
                    ctx.keep_answer
                        .execute(&LensId::parse(&lens)?, aim, instructions_version)?;
                println!("Kept lens '{}' on {}.", answer.lens, answer.target);
                Ok(())
            }
            Self::Write {
                lens,
                target,
                input,
            } => {
                let ctx = scope.open()?;
                let aim = target.aim(&ctx)?;
                let bytes =
                    std::fs::read(&input).map_err(|source| crate::error::Error::CannotRead {
                        path: input.display().to_string(),
                        source,
                    })?;
                let submission = serde_json::from_slice(&bytes)?;
                let answer = ctx
                    .write_answer
                    .execute(&LensId::parse(&lens)?, aim, submission)?;
                println!("Wrote lens '{}' on {}.", answer.lens, answer.target);
                Ok(())
            }
        }
    }
}

impl TargetArgs {
    fn aim(self, ctx: &Ctx) -> Result<Aim> {
        Ok(match (self.block, self.file) {
            (Some(block), _) => Aim::Block(Slug::parse(&block)?),
            (None, Some(file)) => Aim::File(ctx.scope.path(&file)?),
            (None, None) => Aim::Pr,
        })
    }
}
