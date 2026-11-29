use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ReviewInfo {
    pub id: String,
    pub repo: String,
    pub key: String,
    pub alias: String,
    pub root: PathBuf,
    pub branch: String,
    pub base: String,
    pub available: bool,
}

impl ReviewInfo {
    pub fn path(&self) -> String {
        format!("/r/{}/{}", self.repo, self.alias)
    }
    pub fn label(&self) -> String {
        format!("{}/{}", self.repo, self.alias)
    }
}
