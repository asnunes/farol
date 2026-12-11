use super::{LensAnswer, LensId, LensTarget};
use crate::error::Result;

/// The answers written on this branch.
pub trait LensAnswerRepository: Send + Sync {
    fn all(&self) -> Result<Vec<LensAnswer>>;
    fn find(&self, lens: &LensId, target: &LensTarget) -> Result<Option<LensAnswer>>;
    fn write(&self, answer: &LensAnswer) -> Result<()>;
    fn replace(&self, answers: &[LensAnswer]) -> Result<()>;
}

/// The author's definitions travel with a review without changing personal settings.
pub trait ReviewDefinitions: Send + Sync {
    fn load(&self) -> Result<Option<super::EffectiveCatalog>>;
    fn save(&self, definitions: &super::EffectiveCatalog) -> Result<()>;
}
