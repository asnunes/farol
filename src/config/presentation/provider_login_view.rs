use crate::agent::domain::Login;
use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ProviderLoginView {
    pub login: Login,
    pub selectable: bool,
}

impl From<Login> for ProviderLoginView {
    fn from(login: Login) -> Self {
        Self {
            login,
            selectable: login.allows_requests(),
        }
    }
}
