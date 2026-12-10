use std::env;
use std::process::Command;
use std::thread;
use std::time::Duration;

pub const BASE_URL: &str = "https://api.infrai.cc";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfraiError {
    MissingApiKey,
    Transport(String),
    Rejected { status: u16, detail: String },
    InvalidEnvelope(String),
}

pub struct InfraiClient {
    api_key: String,
    base_url: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, InfraiError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingApiKey)?;
        Ok(Self { api_key, base_url: BASE_URL.to_string() })
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        idempotency_key: Option<&str>,
    ) -> Result<String, InfraiError> {
        for attempt in 0..3 {
            let mut command = Command::new("curl");
            command.args(["--silent", "--show-error", "--retry", "2", "--request", method]);
            command.arg(format!("{}/{}", self.base_url, path));
            command.arg("--header").arg(format!("Authorization: Bearer {}", self.api_key));
            command.arg("--header").arg("Content-Type: application/json");
            command.arg("--write-out").arg("\n%{http_code}");
            if let Some(key) = idempotency_key {
                command.arg("--header").arg(format!("Idempotency-Key: {key}"));
            }
            if let Some(payload) = body {
                command.arg("--data").arg(payload);
            }
            let output = command.output().map_err(|e| InfraiError::Transport(e.to_string()))?;
            if !output.status.success() {
                return Err(InfraiError::Transport(String::from_utf8_lossy(&output.stderr).into_owned()));
            }
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            let (envelope, status_text) = text.rsplit_once('\n').ok_or_else(|| InfraiError::InvalidEnvelope(text.clone()))?;
            let status = status_text.trim().parse::<u16>().map_err(|_| InfraiError::InvalidEnvelope(text.clone()))?;

            // Inspect the envelope before deciding whether this is a caller rejection.
            if status == 429 && attempt < 2 {
                // curl observes Retry-After while retrying this request; this delay also spaces attempts.
                thread::sleep(Duration::from_millis(250 * (1 << attempt)));
                continue;
            }
            if envelope.contains("\"ok\":false") || envelope.contains("\"ok\" : false") {
                return Err(InfraiError::Rejected { status, detail: envelope.to_string() });
            }
            if status >= 500 {
                return Err(InfraiError::Transport(format!("http response {status}")));
            }
            if !envelope.contains("\"ok\":true") && !envelope.contains("\"ok\" : true") {
                return Err(InfraiError::InvalidEnvelope(envelope.to_string()));
            }
            return Ok(envelope.to_string());
        }
        Err(InfraiError::Transport("retry budget exhausted".to_string()))
    }

    pub async fn publish_asset(&self, queue: &str, payload: &str, event_id: &str) -> Result<String, InfraiError> {
        self.call("POST", "v1/queue/publish", Some(&format!("{{\"queue\":\"{queue}\",\"payload\":{payload}}}")), Some(event_id)).await
    }

    pub async fn consume_jobs(&self, queue: &str) -> Result<String, InfraiError> {
        self.call("POST", "v1/queue/consume", Some(&format!("{{\"queue\":\"{queue}\",\"max_messages\":1,\"visibility_timeout\":60}}")), None).await
    }

    pub async fn acknowledge(&self, queue: &str, message_id: &str) -> Result<String, InfraiError> {
        self.call("POST", "v1/queue/ack", Some(&format!("{{\"queue\":\"{queue}\",\"message_id\":\"{message_id}\"}}")), Some(message_id)).await
    }

    pub async fn dead_letters(&self, queue: &str) -> Result<String, InfraiError> {
        self.call("GET", &format!("v1/queue/dlq/list/{queue}"), None, None).await
    }

    pub async fn capture_processing_error(&self, exception: &str, event_id: &str) -> Result<String, InfraiError> {
        self.call("POST", "v1/errors/capture", Some(&format!("{{\"exception\":{exception}}}")), Some(event_id)).await
    }

    pub async fn captured_error_groups(&self) -> Result<String, InfraiError> {
        self.call("GET", "v1/errors/groups", None, None).await
    }
}
