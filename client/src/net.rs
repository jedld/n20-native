use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct ApiClient {
    base: String,
    token: Arc<parking_lot::Mutex<Option<String>>>,
    agent: ureq::Agent,
}

impl ApiClient {
    pub fn new(base: impl Into<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .build();
        Self {
            base: base.into().trim_end_matches('/').to_string(),
            token: Arc::new(parking_lot::Mutex::new(None)),
            agent,
        }
    }

    pub fn set_token(&self, token: Option<String>) {
        *self.token.lock() = token;
    }

    pub fn token(&self) -> Option<String> {
        self.token.lock().clone()
    }

    fn url(&self, path: &str) -> String {
        if path.starts_with("http") {
            path.to_string()
        } else if path.starts_with("/api/") {
            format!("{}{}", self.base, path)
        } else if path.starts_with('/') {
            format!("{}{}", self.base, path)
        } else {
            format!("{}/api/v1/{}", self.base, path.trim_start_matches('/'))
        }
    }

    fn with_auth(&self, req: ureq::Request) -> ureq::Request {
        if let Some(token) = self.token() {
            req.set("Authorization", &format!("Bearer {token}"))
        } else {
            req
        }
    }

    pub fn get(&self, path: &str) -> Result<Value> {
        let req = self.with_auth(self.agent.get(&self.url(path)));
        Self::read(req.call())
    }

    pub fn get_query(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let mut req = self.with_auth(self.agent.get(&self.url(path)));
        for (k, v) in query {
            req = req.query(k, v);
        }
        Self::read(req.call())
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value> {
        let req = self.with_auth(self.agent.post(&self.url(path)));
        Self::read(req.send_json(body))
    }

    pub fn download(&self, path: &str) -> Result<Vec<u8>> {
        let req = self.with_auth(self.agent.get(&self.url(path)));
        let response = req.call().map_err(|e| anyhow!(e))?;
        let mut bytes = Vec::new();
        response.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn read(result: Result<ureq::Response, ureq::Error>) -> Result<Value> {
        match result {
            Ok(response) => {
                let text = response.into_string().unwrap_or_default();
                if text.trim().is_empty() {
                    return Ok(json!({}));
                }
                serde_json::from_str(&text).or_else(|_| Ok(json!({ "raw": text })))
            }
            Err(ureq::Error::Status(code, response)) => {
                let text = response.into_string().unwrap_or_default();
                Err(anyhow!("HTTP {code}: {text}"))
            }
            Err(err) => Err(anyhow!(err)),
        }
    }

    pub fn login(&self, username: &str, password: &str) -> Result<Value> {
        let payload = self.post(
            "/api/v1/auth/login",
            json!({"username": username, "password": password}),
        )?;
        if let Some(token) = payload.get("token").and_then(|v| v.as_str()) {
            self.set_token(Some(token.to_string()));
        }
        Ok(payload)
    }

    pub fn logout(&self) -> Result<Value> {
        let payload = self.post("/api/v1/auth/logout", json!({}));
        self.set_token(None);
        payload
    }
}
