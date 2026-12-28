use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::fs::File;
use std::path::Path;
use std::time::Duration;
use ureq::Agent;

#[derive(Clone)]
pub struct HttpClient {
    agent: Agent,
    authorization: Option<String>,
}

#[derive(Debug)]
pub struct UploadResponse {
    pub status: u16,
    pub body: String,
}

impl HttpClient {
    pub fn new(
        username: Option<&str>,
        password: Option<&str>,
        connect_timeout_ms: u64,
        read_timeout_ms: u64,
    ) -> Self {
        let timeout = Duration::from_millis(connect_timeout_ms.max(read_timeout_ms));
        let agent = Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .user_agent("nexus-repo-uploader/1.0.0")
            .build()
            .into();
        Self {
            agent,
            authorization: basic_auth(username, password),
        }
    }

    pub fn exists(&self, url: &str) -> Result<bool, String> {
        let mut request = self.agent.get(url).header("Range", "bytes=0-0");
        if let Some(auth) = &self.authorization {
            request = request.header("Authorization", auth);
        }
        let response = request
            .call()
            .map_err(|e| format!("GET {url} failed: {e}"))?;
        let status = response.status().as_u16();
        match status {
            200 | 206 => Ok(true),
            404 => Ok(false),
            401 | 403 => Err(format!("authentication failed for GET {url} (HTTP {status})")),
            _ => Ok(false),
        }
    }

    pub fn put_file(&self, url: &str, path: &Path) -> Result<UploadResponse, String> {
        let file = File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
        let mut request = self
            .agent
            .put(url)
            .header("Content-Type", "application/octet-stream");
        if let Some(auth) = &self.authorization {
            request = request.header("Authorization", auth);
        }
        let mut response = request
            .send(file)
            .map_err(|e| format!("PUT {url} failed: {e}"))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect();
        Ok(UploadResponse { status, body })
    }
}

impl UploadResponse {
    pub fn success(&self) -> bool {
        matches!(self.status, 200 | 201 | 202 | 204)
    }

    pub fn already_exists(&self) -> bool {
        if self.status == 409 {
            return true;
        }
        let lower = self.body.to_ascii_lowercase();
        self.status == 400
            && (lower.contains("cannot be updated")
                || lower.contains("already exists")
                || lower.contains("repost")
                || lower.contains("updating asset"))
    }
}

fn basic_auth(username: Option<&str>, password: Option<&str>) -> Option<String> {
    let username = username.map(str::trim).filter(|v| !v.is_empty())?;
    let token = format!("{}:{}", username, password.unwrap_or(""));
    Some(format!("Basic {}", STANDARD.encode(token.as_bytes())))
}
