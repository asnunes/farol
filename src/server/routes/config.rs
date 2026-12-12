//! The user's preferences, read and written from the Settings panel.

use crate::agent::domain::ProviderId;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use serde::Deserialize;

use super::super::ConfigUseCases;
use super::batch::{Draft, batch};
use super::fail;
use crate::config::presentation::{AgentsView, ConfigView, ProviderLoginView};

pub(super) async fn get_config(State(state): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    match state.get.execute() {
        Ok(config) => Json(ConfigView::from(config)).into_response(),
        Err(error) => fail(error),
    }
}

pub(super) async fn set_config(
    State(state): State<Arc<ConfigUseCases>>,
    Json(setting): Json<SettingBody>,
) -> impl IntoResponse {
    let key = match crate::config::domain::SettingKey::parse(&setting.key) {
        Ok(key) => key,
        Err(error) => return fail(error.into()),
    };
    match state.set_setting.execute(key, setting.value) {
        Ok(config) => Json(ConfigView::from(config)).into_response(),
        Err(error) => fail(error),
    }
}

pub(super) async fn save_instructions(
    State(state): State<Arc<ConfigUseCases>>,
    Json(drafts): Json<Vec<Draft>>,
) -> impl IntoResponse {
    use crate::config::domain::{SettingKey, SettingValue};
    batch(drafts, move |key, change: Instruction| {
        let key = SettingKey::parse(key)?;
        let saved = match change.value {
            Some(text) => state.set_setting.execute(key, SettingValue::Text(text)),
            None => state.reset_setting.execute(key),
        }?;
        Ok(ConfigView::from(saved))
    })
    .await
}

pub(super) async fn save_agents(
    State(state): State<Arc<ConfigUseCases>>,
    Json(drafts): Json<Vec<Draft>>,
) -> impl IntoResponse {
    batch(drafts, move |id, change: AgentChange| match change {
        AgentChange::Domain { settings } => state
            .set_domain
            .execute(crate::agent::domain::AgentDomain::parse(id)?, settings)
            .map(AgentsView::from),
        AgentChange::Provider { executable } => {
            let provider = id.strip_prefix("providers:").ok_or_else(|| {
                crate::error::Error::msg("Unknown provider. Check Agents settings.")
            })?;
            state
                .set_executable
                .execute(&ProviderId::parse(provider)?, executable)
                .map(AgentsView::from)
        }
    })
    .await
}

/// Back to the default, answering with the configuration as it now stands so
/// the page redraws the field from the server rather than guessing.
pub(super) async fn reset_config(
    State(state): State<Arc<ConfigUseCases>>,
    Path(key): Path<String>,
) -> impl IntoResponse {
    let key = match crate::config::domain::SettingKey::parse(&key) {
        Ok(key) => key,
        Err(error) => return fail(error.into()),
    };
    match state.reset_setting.execute(key) {
        Ok(config) => Json(ConfigView::from(config)).into_response(),
        Err(error) => fail(error),
    }
}

/// The value as JSON wrote it. Whether it suits the key is the setting's to
/// decide, so a mismatch is refused there and names what the key takes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SettingBody {
    key: String,
    value: crate::config::domain::SettingValue,
}

pub(super) async fn provider_logins(State(state): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    match super::away(move || state.provider_logins.execute()).await {
        Ok(logins) => Json(
            logins
                .into_iter()
                .map(|(id, login)| (id, ProviderLoginView::from(login)))
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
        .into_response(),
        Err(e) => fail(e),
    }
}

pub(super) async fn agent_settings(State(state): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    match super::away(move || state.get_agents.execute()).await {
        Ok(view) => Json(AgentsView::from(view)).into_response(),
        Err(e) => fail(e),
    }
}
pub(super) async fn refresh_provider(
    State(state): State<Arc<ConfigUseCases>>,
    Path(id): Path<ProviderId>,
) -> impl IntoResponse {
    match super::away(move || state.refresh_provider.execute(&id)).await {
        Ok(view) => Json(AgentsView::from(view)).into_response(),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Instruction {
    value: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum AgentChange {
    Domain {
        settings: crate::config::domain::agents::DomainSettings,
    },
    Provider {
        executable: Option<std::path::PathBuf>,
    },
}
