use anyhow::{Context, Result, anyhow};
use serde_json::Value;
use tokio::time::sleep;
use tracing::warn;

use crate::config::ResponsesConfig;

#[derive(Clone)]
pub struct OpenAiClient {
    http: reqwest::Client,
    api_key: String,
    org: Option<String>,
    config: ResponsesConfig,
}

impl OpenAiClient {
    pub fn new(
        http: reqwest::Client,
        api_key: String,
        org: Option<String>,
        config: ResponsesConfig,
    ) -> Self {
        Self {
            http,
            api_key,
            org,
            config,
        }
    }

    pub async fn chat(
        &self,
        messages: Vec<Value>,
        model_override: Option<String>,
    ) -> Result<Value> {
        let config = self.config.with_model_override(model_override);
        match self.execute_with_config(messages.clone(), &config).await {
            Ok(value) => Ok(value),
            Err(err) => {
                if let Some(fallback) = config.fallback() {
                    warn!(
                        "primary model failed, attempting fallback model: {}",
                        fallback.model
                    );
                    self.execute_with_config(messages, fallback).await
                } else {
                    Err(err)
                }
            }
        }
    }

    async fn execute_with_config(
        &self,
        messages: Vec<Value>,
        config: &ResponsesConfig,
    ) -> Result<Value> {
        let retry_config = config.retry();
        let mut attempt = 0u32;
        let mut last_error: Option<anyhow::Error> = None;

        while attempt < retry_config.max_attempts.max(1) {
            match self.send_once(messages.clone(), config).await {
                Ok(value) => return Ok(value),
                Err(err) => {
                    attempt += 1;
                    last_error = Some(err);
                    if attempt < retry_config.max_attempts.max(1) {
                        let delay = retry_config.delay_for_attempt(attempt);
                        warn!("retrying OpenAI call after {:?}", delay);
                        sleep(delay).await;
                    }
                }
            }
        }

        Err(last_error.unwrap_or_else(|| anyhow!("OpenAI request failed")))
    }

    async fn send_once(&self, messages: Vec<Value>, config: &ResponsesConfig) -> Result<Value> {
        let body = config.build_request_body(messages);

        let mut request = self
            .http
            .post("https://api.openai.com/v1/responses")
            .bearer_auth(&self.api_key)
            .header("Content-Type", "application/json");

        if let Some(org) = &self.org {
            request = request.header("OpenAI-Organization", org);
        }

        let response = request
            .json(&body)
            .send()
            .await
            .context("failed to send request to OpenAI")?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "<failed to read error body>".to_string());
            return Err(anyhow!("OpenAI HTTP {}: {}", status, text));
        }

        response
            .json()
            .await
            .context("failed to decode OpenAI response body")
    }
}

pub fn extract_primary_text(value: &Value) -> Option<String> {
    value
        .get("output_text")
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .or_else(|| {
            value
                .get("output")
                .and_then(Value::as_array)
                .and_then(|outputs| outputs.first())
                .and_then(|first| first.get("content"))
                .and_then(Value::as_array)
                .and_then(|content| content.first())
                .and_then(|item| item.get("text"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        })
}
