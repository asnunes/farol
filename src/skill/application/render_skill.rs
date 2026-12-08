use super::SkillDocument;
use crate::error::Result;
use crate::lenses::domain::LensCatalog;

#[derive(Clone)]
pub struct RenderSkill;

impl RenderSkill {
    pub fn execute(&self, catalog: &LensCatalog) -> Result<String> {
        Ok(SkillDocument(&catalog.effective()?).to_string())
    }
}
