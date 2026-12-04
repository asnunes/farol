//! The watcher and HTTP responses identify the same persisted bytes. Only a
//! matching version can be ignored; an agent can reply during the original POST.
use serde::Serialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

#[derive(Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub(super) struct Revision {
    pub key: String,
    pub value: Option<String>,
}

impl Revision {
    pub fn of(path: &Path, kind: &str) -> Option<Self> {
        let key = match kind {
            "mode" if path.file_name()? == "review-mode.json" => "mode",
            "progress" if path.file_name()? == "state.json" => "progress",
            "comments"
                if path.extension()? == "md" && path.parent()?.file_name()? == "comments" =>
            {
                path.file_stem()?.to_str()?
            }
            _ => return None,
        };
        let value = match std::fs::read(path) {
            Ok(bytes) => Some(fingerprint(&bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return None,
        };
        Some(Self {
            key: key.into(),
            value,
        })
    }
}

pub(super) fn fingerprint(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
