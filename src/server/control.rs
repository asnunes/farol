use super::{OpenRequest, ReviewInfo, ServerEntry};
use crate::error::{Error, Result};

impl crate::review_sessions::domain::ReviewHost for ServerEntry {
    fn port(&self) -> u16 {
        self.port
    }

    fn open_review(&self, request: &OpenRequest) -> Result<ReviewInfo> {
        let body = serde_json::to_vec(request)?;
        let response = client()
            .post(format!("{}/api/sessions", self.url()))
            .header("content-type", "application/json")
            .send(&body);
        Ok(serde_json::from_str(&answer(response)?)?)
    }

    fn connect_agent(&self, id: &str, agent: &crate::agent::domain::AgentAddress) -> Result<()> {
        answer(
            client()
                .put(format!("{}/api/sessions/{id}/agent", self.url()))
                .header("content-type", "application/json")
                .send(serde_json::to_vec(agent)?.as_slice()),
        )?;
        Ok(())
    }

    fn reviews(&self) -> Result<Vec<ReviewInfo>> {
        Ok(serde_json::from_str(&answer(
            client().get(format!("{}/api/sessions", self.url())).call(),
        )?)?)
    }

    fn close_review(&self, id: &str) -> Result<()> {
        answer(
            client()
                .delete(format!("{}/api/sessions/{id}", self.url()))
                .call(),
        )?;
        Ok(())
    }
}

fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .into()
}

fn answer(
    response: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<String> {
    let mut response = response.map_err(|e| Error::msg(format!("cannot reach Farol: {e}")))?;
    let status = response.status();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::msg(e.to_string()))?;
    if !status.is_success() {
        return Err(Error::msg(body));
    }
    Ok(body)
}
