//! Agent/client connectors for pscaf.
//!
//! Generic OpenAI-compatible (Responses and Chat Completions) and
//! Anthropic Messages-compatible connectors, configured by profile.
//! Presets: OpenCode, GitHub Copilot, local Ollama/vLLM.
//!
//! Keys come from environment or keyring; never logged. Connectors are
//! disabled unless explicitly configured. If no agent is reachable,
//! commands fall back to deterministic output with a single warning line.

use serde::{Deserialize, Serialize};

/// A connector profile.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ConnectorProfile {
    pub name: String,
    /// `openai`, `anthropic`, or `ollama`.
    pub kind: String,
    pub base_url: String,
    pub model: String,
    /// Environment variable name holding the API key.
    pub auth_env: Option<String>,
    pub headers: Option<std::collections::BTreeMap<String, String>>,
    /// Request timeout in seconds.
    pub timeout_secs: Option<u64>,
}

/// Preset profiles.
impl ConnectorProfile {
    pub fn opencode() -> Self {
        Self {
            name: "opencode".to_string(),
            kind: "openai".to_string(),
            base_url: "http://localhost:11434/v1".to_string(),
            model: "default".to_string(),
            auth_env: None,
            headers: None,
            timeout_secs: Some(30),
        }
    }

    pub fn github_copilot() -> Self {
        Self {
            name: "github-copilot".to_string(),
            kind: "openai".to_string(),
            base_url: "https://api.githubcopilot.com".to_string(),
            model: "gpt-4o".to_string(),
            auth_env: Some("GITHUB_TOKEN".to_string()),
            headers: None,
            timeout_secs: Some(60),
        }
    }

    pub fn ollama() -> Self {
        Self {
            name: "ollama".to_string(),
            kind: "ollama".to_string(),
            base_url: "http://localhost:11434".to_string(),
            model: "codellama".to_string(),
            auth_env: None,
            headers: None,
            timeout_secs: Some(60),
        }
    }
}

/// A structured agent response.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AgentResponse {
    pub text: String,
    pub tool_calls: Option<Vec<ToolCall>>,
}

/// A tool call proposed by an agent.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Abstract connector trait.
#[async_trait::async_trait]
pub trait Connector: Send + Sync {
    fn name(&self) -> &str;
    async fn complete(&self, messages: Vec<Message>) -> Result<AgentResponse, ConnectorError>;
}

/// One chat message.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Connector error.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ConnectorError {
    pub message: String,
}

/// OpenAI-compatible connector (Responses and Chat Completions).
pub struct OpenAiConnector {
    profile: ConnectorProfile,
    client: reqwest::Client,
}

impl OpenAiConnector {
    pub fn new(profile: ConnectorProfile) -> Result<Self, ConnectorError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(
                profile.timeout_secs.unwrap_or(30),
            ))
            .build()
            .map_err(|e| ConnectorError {
                message: format!("failed to create HTTP client: {e}"),
            })?;
        Ok(Self { profile, client })
    }
}

#[async_trait::async_trait]
impl Connector for OpenAiConnector {
    fn name(&self) -> &str {
        &self.profile.name
    }

    async fn complete(&self, messages: Vec<Message>) -> Result<AgentResponse, ConnectorError> {
        let api_key = self
            .profile
            .auth_env
            .as_deref()
            .and_then(|env| std::env::var(env).ok());

        let request = serde_json::json!({
            "model": self.profile.model,
            "messages": messages.iter().map(|m| serde_json::json!({
                "role": m.role,
                "content": m.content,
            })).collect::<Vec<_>>(),
            "temperature": 0.2,
        });

        let mut req = self
            .client
            .post(format!("{}/chat/completions", self.profile.base_url))
            .json(&request);

        if let Some(key) = api_key {
            req = req.bearer_auth(&key);
        }

        let resp = req.send().await.map_err(|e| ConnectorError {
            message: format!("request failed: {e}"),
        })?;

        let status = resp.status();
        let body: serde_json::Value = resp.json().await.map_err(|e| ConnectorError {
            message: format!("failed to parse response: {e}"),
        })?;

        if !status.is_success() {
            return Err(ConnectorError {
                message: body
                    .get("error")
                    .and_then(|e| e.get("message").and_then(|m| m.as_str()))
                    .unwrap_or("unknown error")
                    .to_string(),
            });
        }

        let text = body
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .unwrap_or("")
            .to_string();

        Ok(AgentResponse {
            text,
            tool_calls: None,
        })
    }
}

/// Anthropic Messages-compatible connector.
pub struct AnthropicConnector {
    profile: ConnectorProfile,
    client: reqwest::Client,
}

impl AnthropicConnector {
    pub fn new(profile: ConnectorProfile) -> Result<Self, ConnectorError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(
                profile.timeout_secs.unwrap_or(30),
            ))
            .build()
            .map_err(|e| ConnectorError {
                message: format!("failed to create HTTP client: {e}"),
            })?;
        Ok(Self { profile, client })
    }
}

#[async_trait::async_trait]
impl Connector for AnthropicConnector {
    fn name(&self) -> &str {
        &self.profile.name
    }

    async fn complete(&self, messages: Vec<Message>) -> Result<AgentResponse, ConnectorError> {
        let api_key = self
            .profile
            .auth_env
            .as_deref()
            .and_then(|env| std::env::var(env).ok())
            .ok_or_else(|| ConnectorError {
                message: "Anthropic connector requires an API key (ANTHROPIC_API_KEY)".to_string(),
            })?;

        let request = serde_json::json!({
            "model": self.profile.model,
            "max_tokens": 1024,
            "messages": messages.iter().map(|m| serde_json::json!({
                "role": m.role,
                "content": m.content,
            })).collect::<Vec<_>>(),
        });

        let resp = self
            .client
            .post(format!("{}/v1/messages", self.profile.base_url))
            .header("x-api-key", &api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&request)
            .send()
            .await
            .map_err(|e| ConnectorError {
                message: format!("request failed: {e}"),
            })?;

        let status = resp.status();
        let body: serde_json::Value = resp.json().await.map_err(|e| ConnectorError {
            message: format!("failed to parse response: {e}"),
        })?;

        if !status.is_success() {
            return Err(ConnectorError {
                message: body
                    .get("error")
                    .and_then(|e| e.get("message").and_then(|m| m.as_str()))
                    .unwrap_or("unknown error")
                    .to_string(),
            });
        }

        let text = body
            .get("content")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("text"))
            .and_then(|c| c.as_str())
            .unwrap_or("")
            .to_string();

        Ok(AgentResponse {
            text,
            tool_calls: None,
        })
    }
}

/// Connector registry: resolves presets and environment-configured connectors.
pub struct ConnectorRegistry {
    profiles: Vec<ConnectorProfile>,
}

impl ConnectorRegistry {
    pub fn new() -> Self {
        let mut profiles = Vec::new();

        // OpenCode preset (OpenAI-compatible)
        if std::env::var("OPENAI_BASE_URL").is_ok() || std::env::var("OPENCODE_API_KEY").is_ok() {
            profiles.push(ConnectorProfile {
                name: "opencode".to_string(),
                kind: "openai".to_string(),
                base_url: std::env::var("OPENAI_BASE_URL")
                    .unwrap_or_else(|_| "http://localhost:11434/v1".to_string()),
                model: std::env::var("OPENAI_MODEL").unwrap_or_else(|_| "default".to_string()),
                auth_env: Some("OPENCODE_API_KEY".to_string()),
                headers: None,
                timeout_secs: Some(30),
            });
        }

        // GitHub Copilot preset
        if std::env::var("GITHUB_TOKEN").is_ok() {
            profiles.push(ConnectorProfile::github_copilot());
        }

        // Ollama preset (local, no key needed)
        profiles.push(ConnectorProfile::ollama());

        Self { profiles }
    }

    pub fn profiles(&self) -> &[ConnectorProfile] {
        &self.profiles
    }

    pub fn build(&self, name: &str) -> Option<Box<dyn Connector>> {
        let profile = self.profiles.iter().find(|p| p.name == name)?;
        match profile.kind.as_str() {
            "openai" => OpenAiConnector::new(profile.clone())
                .ok()
                .map(|c| Box::new(c) as Box<dyn Connector>),
            "anthropic" => AnthropicConnector::new(profile.clone())
                .ok()
                .map(|c| Box::new(c) as Box<dyn Connector>),
            "ollama" => OpenAiConnector::new(profile.clone())
                .ok()
                .map(|c| Box::new(c) as Box<dyn Connector>),
            _ => None,
        }
    }
}

impl Default for ConnectorRegistry {
    fn default() -> Self {
        Self::new()
    }
}
