//! The lenses in effect: the ones farol ships, as the user left them, then the
//! ones the user made.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::built_in::{BUILT_IN, built_in};
use super::highlight::shipped_highlights;
use super::{
    HighlightDefinition, HighlightId, HighlightSelection, LensDefinition, LensError, LensGroup,
    LensId, stable_hash,
};
use crate::error::Result;

/// Only what the user changed is stored, as with settings: a lens farol ships
/// that nobody edited follows the prompt a later version ships, and switching
/// one on or off is kept apart from editing it so that it does not freeze the
/// prompt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensCatalog {
    #[serde(skip)]
    imported: bool,
    /// Lenses the user made, and shipped ones they edited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lenses: Vec<LensDefinition>,
    /// Lenses switched away from how they ship, or from how they were made.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    switched: BTreeMap<LensId, bool>,
    /// Shipped lenses the user deleted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deleted: Vec<LensId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    highlights: Vec<HighlightDefinition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deleted_highlights: Vec<HighlightId>,
}

impl LensCatalog {
    pub fn from_effective(effective: &EffectiveCatalog) -> Result<Self> {
        let mut unique = std::collections::BTreeSet::new();
        for lens in &effective.lenses {
            words(&lens.title, &lens.prompt)?;
            if !unique.insert(lens.id.clone()) {
                return Err(LensError::Configuration(format!(
                    "duplicate lens '{}' in imported definitions",
                    lens.id
                ))
                .into());
            }
        }
        let mut unique = std::collections::BTreeSet::new();
        for highlight in &effective.highlights {
            words(&highlight.title, &highlight.prompt)?;
            if !unique.insert(highlight.id.clone()) {
                return Err(LensError::Configuration(format!(
                    "duplicate highlight '{}' in imported definitions",
                    highlight.id
                ))
                .into());
            }
        }
        let catalog = Self {
            imported: true,
            lenses: effective.lenses.clone(),
            switched: effective
                .lenses
                .iter()
                .map(|l| (l.id.clone(), true))
                .collect(),
            deleted: BUILT_IN
                .iter()
                .filter(|b| !effective.lenses.iter().any(|l| l.id.as_str() == b.id))
                .map(|b| LensId::parse(b.id).unwrap())
                .collect(),
            highlights: effective.highlights.clone(),
            deleted_highlights: shipped_highlights()
                .iter()
                .filter(|h| !effective.highlights.iter().any(|given| given.id == h.id))
                .map(|h| h.id.clone())
                .collect(),
        };
        catalog.effective()?;
        Ok(catalog)
    }

    /// Every lens, in the order the screen lists them: shipped first, then the
    /// user's, each group keeping its own order.
    pub fn all(&self) -> Vec<LensEntry> {
        let shipped = BUILT_IN
            .iter()
            .filter(|lens| !self.deleted.iter().any(|id| id.as_str() == lens.id))
            .map(|lens| {
                let shipped = lens.definition();
                let definition = self.stored(&shipped.id).cloned().unwrap_or(shipped);
                LensEntry {
                    enabled: self
                        .switched
                        .get(&definition.id)
                        .copied()
                        .unwrap_or(lens.enabled),
                    built_in: true,
                    definition,
                }
            });
        let made = self
            .lenses
            .iter()
            .filter(|lens| built_in(lens.id.as_str()).is_none())
            .map(|lens| LensEntry {
                enabled: self.switched.get(&lens.id).copied().unwrap_or(true),
                built_in: false,
                definition: lens.clone(),
            });
        shipped.chain(made).collect()
    }

    /// The lenses the session is asked to write.
    pub fn enabled(&self) -> Vec<LensDefinition> {
        self.all()
            .into_iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.definition)
            .collect()
    }

    pub fn require(&self, id: &LensId) -> std::result::Result<LensEntry, LensError> {
        let all = self.all();
        all.iter()
            .find(|entry| &entry.definition.id == id)
            .cloned()
            .ok_or_else(|| LensError::UnknownLens {
                id: id.to_string(),
                known: all.iter().map(|e| e.definition.id.to_string()).collect(),
            })
    }

    /// A new lens, its id made from the title and never one already taken.
    pub fn add(
        &mut self,
        title: &str,
        group: LensGroup,
        prompt: &str,
    ) -> std::result::Result<LensDefinition, LensError> {
        let (title, prompt) = words(title, prompt)?;
        let base = LensId::from_title(&title);
        let taken = |id: &LensId| {
            built_in(id.as_str()).is_some() || self.lenses.iter().any(|lens| &lens.id == id)
        };
        let id = if taken(&base) {
            (2..)
                .map(|n| {
                    LensId::parse(&format!("{base}-{n}")).expect("a suffix keeps the id valid")
                })
                .find(|id| !taken(id))
                .expect("some suffix is always free")
        } else {
            base
        };
        let lens = LensDefinition {
            id,
            title,
            group,
            prompt,
            highlights: vec![],
        };
        self.lenses.push(lens.clone());
        Ok(lens)
    }

    /// Change a lens's words. A shipped lens edited back to what farol ships is
    /// forgotten rather than stored, so it follows the next default again.
    pub fn update(
        &mut self,
        id: &LensId,
        title: Option<&str>,
        prompt: Option<&str>,
    ) -> std::result::Result<(), LensError> {
        let current = self.require(id)?.definition;
        let (title, prompt) = words(
            title.unwrap_or(&current.title),
            prompt.unwrap_or(&current.prompt),
        )?;
        let edited = LensDefinition {
            title,
            prompt,
            ..current
        };
        let shipped = built_in(id.as_str()).map(|lens| lens.definition());
        let at = self.lenses.iter().position(|lens| &lens.id == id);
        match (at, shipped.as_ref() == Some(&edited)) {
            (Some(at), true) => {
                self.lenses.remove(at);
            }
            (Some(at), false) => self.lenses[at] = edited,
            (None, false) => self.lenses.push(edited),
            (None, true) => {}
        }
        Ok(())
    }

    pub fn switch(&mut self, id: &LensId, enabled: bool) -> std::result::Result<(), LensError> {
        self.require(id)?;
        let default = built_in(id.as_str())
            .map(|lens| lens.enabled)
            .unwrap_or(true);
        if enabled == default {
            self.switched.remove(id);
        } else {
            self.switched.insert(id.clone(), enabled);
        }
        Ok(())
    }

    /// Gone for good, shipped or made.
    pub fn delete(&mut self, id: &LensId) -> std::result::Result<(), LensError> {
        self.require(id)?;
        self.lenses.retain(|lens| &lens.id != id);
        self.switched.remove(id);
        if built_in(id.as_str()).is_some() {
            self.deleted.push(id.clone());
        }
        Ok(())
    }

    pub fn is_imported(&self) -> bool {
        self.imported
    }

    pub fn highlights(&self) -> Vec<HighlightDefinition> {
        let mut all = shipped_highlights();
        all.retain(|h| !self.deleted_highlights.contains(&h.id));
        for highlight in &self.highlights {
            if let Some(existing) = all.iter_mut().find(|h| h.id == highlight.id) {
                *existing = highlight.clone();
            } else {
                all.push(highlight.clone());
            }
        }
        all
    }

    pub fn highlight(&self, id: &HighlightId) -> Result<HighlightDefinition> {
        self.highlights().into_iter().find(|h| &h.id == id).ok_or_else(|| LensError::Configuration(
            format!("unknown highlight '{id}'. Run farol highlight list to choose an existing definition.")
        ).into())
    }

    pub fn add_highlight(
        &mut self,
        title: &str,
        prompt: &str,
        collapsed: bool,
    ) -> Result<HighlightId> {
        let (title, prompt) = words(title, prompt)?;
        let base = HighlightId::from_title(&title);
        let taken = |id: &HighlightId| {
            self.highlights()
                .iter()
                .chain(shipped_highlights().iter())
                .any(|h| &h.id == id)
        };
        let id = if taken(&base) {
            (2..)
                .map(|n| HighlightId::parse(&format!("{base}-{n}")).unwrap())
                .find(|id| !taken(id))
                .unwrap()
        } else {
            base
        };
        self.highlights.push(HighlightDefinition {
            id: id.clone(),
            title,
            prompt,
            collapsed,
        });
        Ok(id)
    }

    pub fn update_highlight(
        &mut self,
        id: &HighlightId,
        title: Option<&str>,
        prompt: Option<&str>,
        collapsed: Option<bool>,
    ) -> Result<()> {
        let current = self.highlight(id)?;
        let (title, prompt) = words(
            title.unwrap_or(&current.title),
            prompt.unwrap_or(&current.prompt),
        )?;
        let updated = HighlightDefinition {
            title,
            prompt,
            collapsed: collapsed.unwrap_or(current.collapsed),
            ..current
        };
        self.highlights.retain(|h| &h.id != id);
        if !shipped_highlights().contains(&updated) {
            self.highlights.push(updated);
        }
        Ok(())
    }

    pub fn delete_highlight(&mut self, id: &HighlightId) -> Result<()> {
        self.highlight(id)?;
        if let Some(lens) = self.all().iter().find(|l| {
            l.definition
                .highlights
                .iter()
                .any(|h| &h.highlight_id == id)
        }) {
            return Err(LensError::Configuration(format!("highlight '{id}' is selected by '{}'. Run farol lens unselect {} {id} before deleting it.", lens.definition.id, lens.definition.id)).into());
        }
        self.highlights.retain(|h| &h.id != id);
        if shipped_highlights().iter().any(|h| &h.id == id) {
            self.deleted_highlights.push(id.clone());
        }
        Ok(())
    }

    pub fn configure(
        &mut self,
        id: &LensId,
        group: Option<LensGroup>,
        selections: Option<Vec<HighlightSelection>>,
    ) -> Result<()> {
        let mut lens = self.require(id)?.definition;
        if let Some(group) = group {
            lens.group = group;
        }
        if let Some(selections) = selections {
            let mut unique = std::collections::BTreeSet::new();
            for selection in &selections {
                if !unique.insert(selection.highlight_id.clone()) {
                    return Err(LensError::Configuration(format!(
                        "highlight '{}' is selected twice. Keep one selection.",
                        selection.highlight_id
                    ))
                    .into());
                }
                if !lens
                    .highlights
                    .iter()
                    .any(|h| h.highlight_id == selection.highlight_id)
                {
                    self.highlight(&selection.highlight_id)?;
                }
            }
            lens.highlights = selections;
        }
        self.lenses.retain(|l| &l.id != id);
        if built_in(id.as_str()).map(|l| l.definition()).as_ref() != Some(&lens) {
            self.lenses.push(lens);
        }
        Ok(())
    }

    pub fn problems(&self) -> Vec<String> {
        self.all().iter().flat_map(|entry| entry.definition.highlights.iter().filter_map(|selection| {
            self.highlight(&selection.highlight_id).err().map(|_| format!("lens '{}' selects missing highlight '{}'. Run farol lens unselect {} {}.", entry.definition.id, selection.highlight_id, entry.definition.id, selection.highlight_id))
        })).collect()
    }

    pub fn effective(&self) -> Result<EffectiveCatalog> {
        if let Some(problem) = self.problems().first() {
            return Err(LensError::Configuration(problem.clone()).into());
        }
        Ok(EffectiveCatalog {
            lenses: self.enabled(),
            highlights: self.highlights(),
        })
    }

    pub fn instructions_version(&self, id: &LensId) -> Result<String> {
        let lens = self.require(id)?.definition;
        let highlights = lens
            .highlights
            .iter()
            .map(|s| {
                self.highlight(&s.highlight_id).map(|h| {
                    (
                        s.highlight_id.clone(),
                        h.prompt,
                        s.additional_prompt.clone(),
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(stable_hash(&serde_json::to_string(&(
            lens.prompt,
            highlights,
        ))?))
    }

    fn stored(&self, id: &LensId) -> Option<&LensDefinition> {
        self.lenses.iter().find(|lens| &lens.id == id)
    }
}

/// A lens as it is in effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LensEntry {
    pub definition: LensDefinition,
    pub enabled: bool,
    pub built_in: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectiveCatalog {
    pub lenses: Vec<LensDefinition>,
    pub highlights: Vec<HighlightDefinition>,
}

pub trait ConfigPublished: Send + Sync {
    fn published(&self, catalog: &EffectiveCatalog) -> Result<()>;
}

pub trait LensCatalogRepository: Send + Sync {
    fn read(&self) -> Result<LensCatalog>;
    fn write(&self, catalog: &LensCatalog) -> Result<()>;
}

fn words(title: &str, prompt: &str) -> std::result::Result<(String, String), LensError> {
    let (title, prompt) = (title.trim(), prompt.trim());
    if title.is_empty() {
        return Err(LensError::NoTitle);
    }
    if prompt.is_empty() {
        return Err(LensError::NoPrompt);
    }
    Ok((title.to_string(), prompt.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> LensId {
        LensId::parse(raw).unwrap()
    }

    #[test]
    fn a_catalog_nobody_touched_is_what_farol_ships_and_stores_nothing() {
        let catalog = LensCatalog::default();

        let on: Vec<_> = catalog
            .enabled()
            .into_iter()
            .map(|l| l.id.to_string())
            .collect();
        assert_eq!(
            on,
            vec!["overview", "risk", "evidence", "summary", "tests", "smell"]
        );
        assert_eq!(
            serde_json::to_value(&catalog).unwrap(),
            serde_json::json!({})
        );
    }

    #[test]
    fn switching_a_shipped_lens_does_not_freeze_its_prompt() {
        let mut catalog = LensCatalog::default();

        catalog.switch(&id("vocabulary"), true).unwrap();
        catalog.switch(&id("overview"), false).unwrap();

        assert_eq!(
            serde_json::to_value(&catalog).unwrap(),
            serde_json::json!({"switched": {"overview": false, "vocabulary": true}}),
            "a prompt shipped later has to reach whoever only switched the lens"
        );
        catalog.switch(&id("overview"), true).unwrap();
        assert!(
            !serde_json::to_value(&catalog).unwrap()["switched"]
                .as_object()
                .unwrap()
                .contains_key("overview")
        );
    }

    #[test]
    fn a_shipped_lens_edited_back_to_how_it_ships_is_forgotten() {
        let mut catalog = LensCatalog::default();
        let shipped = catalog.require(&id("risk")).unwrap().definition;

        catalog
            .update(&id("risk"), None, Some("Only the risk."))
            .unwrap();
        assert_eq!(
            catalog.require(&id("risk")).unwrap().definition.prompt,
            "Only the risk."
        );
        catalog
            .update(&id("risk"), None, Some(&shipped.prompt))
            .unwrap();

        assert_eq!(catalog, LensCatalog::default());
    }

    #[test]
    fn a_deleted_lens_is_gone_for_good() {
        let mut catalog = LensCatalog::default();
        let made = catalog
            .add("Migrations", LensGroup::File, "What each migration does.")
            .unwrap();

        catalog.delete(&id("risk")).unwrap();
        catalog.delete(&made.id).unwrap();

        assert!(catalog.require(&id("risk")).is_err());
        assert!(catalog.require(&made.id).is_err());
    }

    #[test]
    fn a_new_lens_never_takes_an_id_already_used() {
        let mut catalog = LensCatalog::default();

        let first = catalog.add("Tests", LensGroup::Block, "x").unwrap();
        let second = catalog.add("Tests", LensGroup::Block, "x").unwrap();

        assert_eq!(first.id.as_str(), "tests-2", "a shipped id is taken too");
        assert_eq!(second.id.as_str(), "tests-3");
    }

    #[test]
    fn a_lens_without_words_is_refused() {
        let mut catalog = LensCatalog::default();
        assert!(catalog.add(" ", LensGroup::Pr, "x").is_err());
        assert!(catalog.add("Title", LensGroup::Pr, " ").is_err());
    }

    #[test]
    fn an_unknown_lens_is_refused_naming_the_ones_there_are() {
        let error = LensCatalog::default()
            .require(&id("risks"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("risk"), "{error}");
        assert!(error.contains("farol lens list"), "{error}");
    }
}
