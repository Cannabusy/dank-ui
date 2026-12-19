//! Minimal OpenAI-compatible client for the [Venice AI](https://docs.venice.ai) inference API.
//!
//! The API key is read from the `VENICE_API_KEY` environment variable (loaded
//! from a gitignored `.env` file via `dotenvy`), never hardcoded.

use serde::{Deserialize, Serialize};

/// Default Venice AI OpenAI-compatible base URL.
pub const DEFAULT_BASE_URL: &str = "https://api.venice.ai/api/v1";
/// Default model (GLM 5.2).
pub const DEFAULT_MODEL: &str = "zai-org-glm-5-2";

/// Errors that can occur while talking to the Venice API.
#[derive(Debug)]
pub enum VeniceError {
    /// `VENICE_API_KEY` was not set in the environment.
    MissingApiKey,
    /// HTTP / transport failure (includes status + body text).
    Transport(String),
    /// The response body could not be decoded as JSON.
    Decode(String),
    /// The response contained no usable message content.
    EmptyResponse,
}

impl std::fmt::Display for VeniceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VeniceError::MissingApiKey => write!(f, "VENICE_API_KEY is not set"),
            VeniceError::Transport(s) => write!(f, "request failed: {s}"),
            VeniceError::Decode(s) => write!(f, "failed to decode response: {s}"),
            VeniceError::EmptyResponse => write!(f, "response contained no message content"),
        }
    }
}

impl std::error::Error for VeniceError {}

/// A single chat message (request side).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self { role: "system".into(), content: content.into() }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".into(), content: content.into() }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: "assistant".into(), content: content.into() }
    }
}

/// Token usage reported by the API, if present.
#[derive(Debug, Clone, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub prompt_tokens: Option<u64>,
    #[serde(default)]
    pub completion_tokens: Option<u64>,
    #[serde(default)]
    pub total_tokens: Option<u64>,
}

/// Full `/chat/completions` response (only the fields we care about).
#[derive(Debug, Clone, Deserialize)]
pub struct ChatResponse {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub choices: Vec<ChatChoice>,
    #[serde(default)]
    pub usage: Option<Usage>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatChoice {
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub message: Option<ResponseMessage>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResponseMessage {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}

/// OpenAI-compatible client pointed at the Venice AI API.
pub struct VeniceClient {
    agent: ureq::Agent,
    base_url: String,
    api_key: String,
    model: String,
}

impl VeniceClient {
    /// Build a client from environment variables:
    /// - `VENICE_API_KEY` (required)
    /// - `VENICE_BASE_URL` (optional, defaults to `DEFAULT_BASE_URL`)
    /// - `VENICE_MODEL` (optional, defaults to `DEFAULT_MODEL`)
    pub fn from_env() -> Result<Self, VeniceError> {
        let api_key = std::env::var("VENICE_API_KEY").map_err(|_| VeniceError::MissingApiKey)?;
        let base_url =
            std::env::var("VENICE_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        let model = std::env::var("VENICE_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());
        Ok(Self::new(api_key, base_url, model))
    }

    /// Explicit constructor (does not touch the environment).
    pub fn new(api_key: impl Into<String>, base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            agent: ureq::AgentBuilder::new().build(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            model: model.into(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Non-streaming `/chat/completions` call returning the assistant message text.
    pub fn chat(&self, messages: &[ChatMessage]) -> Result<ChatResponse, VeniceError> {
        let body = serde_json::json!({
            "model": self.model,
            "messages": messages,
            "stream": false,
        });

        let response = self
            .agent
            .post(&format!("{}/chat/completions", self.base_url))
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|e| VeniceError::Transport(format_ureq_error(e)))?;

        response
            .into_json::<ChatResponse>()
            .map_err(|e| VeniceError::Decode(e.to_string()))
    }

    /// Convenience helper: single user prompt -> assistant text reply.
    pub fn ask(&self, prompt: &str) -> Result<String, VeniceError> {
        let response = self.chat(&[ChatMessage::user(prompt)])?;
        response
            .choices
            .first()
            .and_then(|c| c.message.as_ref())
            .and_then(|m| m.content.clone())
            .filter(|c| !c.trim().is_empty())
            .ok_or(VeniceError::EmptyResponse)
    }
}

/// ureq folds non-2xx responses into `Error::Status`; surface status + body.
fn format_ureq_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let snippet: String = body.chars().take(400).collect();
            format!("HTTP {code}: {snippet}")
        }
        other => other.to_string(),
    }
}
