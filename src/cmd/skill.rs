use crate::error::Result;
use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub(super) enum SkillAction {
    /// Print the skill generated from the current personal configuration.
    Render,
    /// Install Farol and its companion skills in a chosen skills root.
    Install {
        #[arg(long)]
        dir: PathBuf,
    },
    /// Refresh the registered installations using the current configuration.
    Refresh,
}

impl SkillAction {
    pub fn run(self) -> Result<()> {
        let cases = super::wiring::config_cases()?;
        let catalog = cases.list_lenses.execute()?;
        match self {
            Self::Render => print!("{}", cases.render_skill.execute(&catalog)?),
            Self::Install { dir } => {
                super::wiring::skill_cases()?
                    .0
                    .execute(&dir, &catalog.effective()?)?;
                println!(
                    "Installed Farol, companion skills and checkout helper in {}",
                    dir.display()
                );
            }
            Self::Refresh => {
                super::wiring::skill_cases()?
                    .1
                    .execute(&catalog.effective()?)?;
                println!("Registered Farol installations refreshed.");
            }
        }
        Ok(())
    }
}
