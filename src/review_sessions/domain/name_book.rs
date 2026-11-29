use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::NameError;

/// Only the keys are permanent. An alias belongs to its worktree while open.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct NameBook {
    repositories: BTreeMap<PathBuf, String>,
    worktrees: BTreeMap<PathBuf, BTreeMap<PathBuf, Names>>,
}

impl NameBook {
    pub fn assign(
        &mut self,
        common: &Path,
        root: &Path,
        origin_project: Option<&str>,
        requested: Option<&str>,
        occupied: &BTreeSet<String>,
    ) -> Result<Names, NameError> {
        if let Some(alias) = requested
            && (alias.is_empty() || segment(alias) != alias)
        {
            return Err(NameError::InvalidAlias);
        }
        let repo = match self.repositories.get(common) {
            Some(repo) => repo.clone(),
            None => {
                let main = common.parent().unwrap_or(common);
                let checkout = main.file_name().unwrap_or_default().to_string_lossy();
                let repo = unique(origin_project.unwrap_or(&checkout), main.parent(), |name| {
                    self.repositories.values().any(|r| r == name)
                });
                self.repositories.insert(common.to_owned(), repo.clone());
                repo
            }
        };
        let trees = self.worktrees.entry(common.to_owned()).or_default();
        let remembered = trees.get(root);
        let key = remembered.map(|n| n.key.clone()).unwrap_or_else(|| {
            unique(
                &root.file_name().unwrap_or_default().to_string_lossy(),
                root.parent(),
                |name| trees.values().any(|n| n.key == name),
            )
        });
        let used = |alias: &str| occupied.contains(&format!("{repo}/{alias}"));
        let alias = match requested.or(remembered.map(|n| n.alias.as_str())) {
            Some(alias) if used(alias) => {
                return Err(NameError::AliasInUse(format!("{repo}/{alias}")));
            }
            Some(alias) => alias.to_string(),
            None => unique(&key, None, used),
        };
        let names = Names { repo, key, alias };
        trees.insert(root.to_owned(), names.clone());
        Ok(names)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Names {
    pub repo: String,
    pub key: String,
    pub alias: String,
}

fn unique(raw: &str, parent: Option<&Path>, used: impl Fn(&str) -> bool) -> String {
    let mut name = segment(raw);
    if name.is_empty() {
        name = "review".into();
    }
    for path in parent.into_iter().flat_map(Path::ancestors) {
        if !used(&name) {
            return name;
        }
        let prefix = segment(&path.file_name().unwrap_or_default().to_string_lossy());
        if !prefix.is_empty() {
            name = format!("{prefix}-{name}");
        }
    }
    if !used(&name) {
        return name;
    }
    (2..)
        .map(|n| format!("{name}-{n}"))
        .find(|n| !used(n))
        .unwrap()
}

fn segment(raw: &str) -> String {
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homonymous_projects_and_worktrees_keep_their_keys_after_reopening() {
        let mut book = NameBook::default();
        let first = Path::new("/clients/api/.git");
        let second = Path::new("/personal/api/.git");
        let left = Path::new("/teams/payments/fix");
        let right = Path::new("/teams/search/fix");
        let empty = BTreeSet::new();
        let a = book.assign(first, left, None, None, &empty).unwrap();
        let b = book.assign(second, right, None, None, &empty).unwrap();
        assert_eq!(a.repo, "api");
        assert_eq!(b.repo, "personal-api");
        let c = book.assign(first, right, None, Some("w"), &empty).unwrap();
        assert_eq!(c.key, "search-fix");
        assert_eq!(c.alias, "w");
        let mut reopened: NameBook =
            serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
        assert_eq!(
            reopened
                .assign(first, right, None, None, &empty)
                .unwrap()
                .key,
            c.key
        );
        assert_eq!(
            reopened
                .assign(second, right, None, None, &empty)
                .unwrap()
                .repo,
            b.repo
        );
    }

    #[test]
    fn a_clone_uses_the_origin_project_even_when_its_checkout_has_another_name() {
        let mut book = NameBook::default();
        let names = book
            .assign(
                Path::new("/local/.git"),
                Path::new("/trees/feature"),
                Some("upstream"),
                None,
                &BTreeSet::new(),
            )
            .unwrap();
        assert_eq!(names.repo, "upstream");
    }

    #[test]
    fn closing_releases_the_alias_and_reopening_tries_the_remembered_name() {
        let mut book = NameBook::default();
        let common = Path::new("/api/.git");
        let empty = BTreeSet::new();
        book.assign(common, Path::new("/a"), None, Some("search"), &empty)
            .unwrap();
        book.assign(common, Path::new("/b"), None, Some("search"), &empty)
            .unwrap();
        let active = BTreeSet::from(["api/search".into()]);
        assert!(
            book.assign(common, Path::new("/a"), None, None, &active)
                .is_err()
        );
        let names = book
            .assign(common, Path::new("/a"), None, None, &empty)
            .unwrap();
        assert_eq!(names.alias, "search");
        assert_eq!(names.key, "a");
    }
}
