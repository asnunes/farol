use std::collections::BTreeMap;

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::{away, fail};
use crate::error::Result;

/// Each draft has its own acknowledgement. A rejected field must not hide
/// successful siblings or make the next Save repeat them.
pub(super) async fn batch<C, T, F>(drafts: Vec<Draft>, apply: F) -> Response
where
    C: DeserializeOwned,
    T: Serialize,
    F: Fn(&str, C) -> Result<T> + Send + 'static,
{
    away(move || {
        let mut resource = None;
        let mut errors = BTreeMap::new();
        for draft in drafts {
            let result = serde_json::from_value(Value::Object(draft.fields))
                .map_err(|e| e.to_string())
                .and_then(|change| apply(&draft.key, change).map_err(|e| e.to_string()));
            match result {
                Ok(saved) => resource = Some(saved),
                Err(reason) => {
                    errors.insert(draft.key, reason);
                }
            }
        }
        Ok(Json(BatchResult { resource, errors }).into_response())
    })
    .await
    .unwrap_or_else(fail)
}

#[derive(Deserialize)]
pub(super) struct Draft {
    key: String,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

#[derive(Serialize)]
struct BatchResult<T> {
    resource: Option<T>,
    errors: BTreeMap<String, String>,
}
