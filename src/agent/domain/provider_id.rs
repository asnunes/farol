use super::AgentError;
use serde::{Deserialize, Serialize};

/// Provider identifiers also name catalog files, so every source must enforce the same alphabet.
#[derive(Debug, Clone, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ProviderId(String);

impl ProviderId {
    pub fn parse(value: &str) -> Result<Self, AgentError> {
        if value.is_empty()
            || !value
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return Err(AgentError::InvalidProviderId);
        }
        Ok(Self(value.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ProviderId {
    type Error = AgentError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_and_requested_ids_follow_the_same_rules() {
        for invalid in ["", "Upper", "other/path", ".."] {
            assert!(ProviderId::parse(invalid).is_err());
            assert!(serde_json::from_value::<ProviderId>(serde_json::json!(invalid)).is_err());
        }
        assert_eq!(ProviderId::parse("work-2").unwrap().as_str(), "work-2");
    }
}
