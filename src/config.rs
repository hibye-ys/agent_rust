use std::{fs, path::Path};

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Map, Number, Value};

/// Configuration for building OpenAI Responses API requests.
#[derive(Clone, Debug, Deserialize)]
pub struct ResponsesConfig {
    pub model: String,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub max_output_tokens: Option<u32>,
    #[serde(default)]
    pub frequency_penalty: Option<f32>,
    #[serde(default)]
    pub presence_penalty: Option<f32>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub stop: Vec<String>,
    #[serde(default)]
    pub metadata: Option<Value>,
    #[serde(default)]
    pub parallel_tool_calls: Option<bool>,
    #[serde(default)]
    pub tools: Vec<Value>,
    #[serde(default)]
    pub tool_choice: Option<Value>,
    #[serde(default)]
    pub response_format: Option<Value>,
    #[serde(default)]
    pub reasoning: Option<Value>,
    #[serde(default)]
    pub modalities: Vec<String>,
    #[serde(default)]
    pub audio: Option<Value>,
    #[serde(default)]
    pub video: Option<Value>,
    #[serde(default)]
    pub logprobs: Option<bool>,
    #[serde(default)]
    pub top_logprobs: Option<u32>,
    #[serde(default)]
    pub stream: Option<bool>,
    #[serde(default)]
    pub retry: RetryConfig,
    #[serde(default)]
    pub fallback: Option<Box<ResponsesConfig>>,
}

impl ResponsesConfig {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path)
            .with_context(|| format!("failed to read config file at {}", path.display()))?;
        let config: ResponsesConfig = serde_yaml::from_str(&contents)
            .with_context(|| format!("failed to parse YAML config at {}", path.display()))?;
        if config.model.trim().is_empty() {
            anyhow::bail!("model must not be empty in responses config");
        }
        Ok(config)
    }

    pub fn build_request_body(&self, input: Vec<Value>) -> Value {
        let mut body = Map::new();
        body.insert("model".to_string(), Value::String(self.model.clone()));
        body.insert("input".to_string(), Value::Array(input));

        insert_f32(&mut body, "temperature", self.temperature);
        insert_f32(&mut body, "top_p", self.top_p);
        insert_u32(&mut body, "max_output_tokens", self.max_output_tokens);
        insert_f32(&mut body, "frequency_penalty", self.frequency_penalty);
        insert_f32(&mut body, "presence_penalty", self.presence_penalty);
        insert_u64(&mut body, "seed", self.seed);

        if !self.stop.is_empty() {
            body.insert(
                "stop".to_string(),
                Value::Array(self.stop.iter().cloned().map(Value::String).collect()),
            );
        }

        if let Some(metadata) = &self.metadata {
            body.insert("metadata".to_string(), metadata.clone());
        }
        if let Some(reasoning) = &self.reasoning {
            body.insert("reasoning".to_string(), reasoning.clone());
        }
        if let Some(response_format) = &self.response_format {
            body.insert("response_format".to_string(), response_format.clone());
        }
        if let Some(tool_choice) = &self.tool_choice {
            body.insert("tool_choice".to_string(), tool_choice.clone());
        }
        if let Some(audio) = &self.audio {
            body.insert("audio".to_string(), audio.clone());
        }
        if let Some(video) = &self.video {
            body.insert("video".to_string(), video.clone());
        }
        if let Some(parallel_tool_calls) = self.parallel_tool_calls {
            body.insert(
                "parallel_tool_calls".to_string(),
                Value::Bool(parallel_tool_calls),
            );
        }
        if let Some(logprobs) = self.logprobs {
            body.insert("logprobs".to_string(), Value::Bool(logprobs));
        }
        insert_u32(&mut body, "top_logprobs", self.top_logprobs);
        if let Some(stream) = self.stream {
            body.insert("stream".to_string(), Value::Bool(stream));
        }

        if !self.tools.is_empty() {
            body.insert("tools".to_string(), Value::Array(self.tools.clone()));
        }
        if !self.modalities.is_empty() {
            body.insert(
                "modalities".to_string(),
                Value::Array(self.modalities.iter().cloned().map(Value::String).collect()),
            );
        }

        Value::Object(body)
    }

    pub fn retry(&self) -> &RetryConfig {
        &self.retry
    }

    pub fn fallback(&self) -> Option<&ResponsesConfig> {
        self.fallback.as_deref()
    }

    pub fn with_model_override(&self, model: Option<String>) -> ResponsesConfig {
        let mut clone = self.clone();
        if let Some(model) = model {
            clone.model = model;
        }
        clone
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct RetryConfig {
    #[serde(default = "RetryConfig::default_max_attempts")]
    pub max_attempts: u32,
    #[serde(default = "RetryConfig::default_delay_ms")]
    pub delay_ms: u64,
}

impl RetryConfig {
    const fn default_max_attempts() -> u32 {
        3
    }

    const fn default_delay_ms() -> u64 {
        200
    }

    pub fn delay_for_attempt(&self, attempt: u32) -> std::time::Duration {
        let multiplier = attempt.max(1) as u64;
        std::time::Duration::from_millis(self.delay_ms.saturating_mul(multiplier))
    }
}

impl Default for RetryConfig {
    fn default() -> Self {
        RetryConfig {
            max_attempts: Self::default_max_attempts(),
            delay_ms: Self::default_delay_ms(),
        }
    }
}

fn insert_f32(map: &mut Map<String, Value>, key: &str, value: Option<f32>) {
    if let Some(value) = value {
        if let Some(number) = Number::from_f64(value as f64) {
            map.insert(key.to_string(), Value::Number(number));
        }
    }
}

fn insert_u32(map: &mut Map<String, Value>, key: &str, value: Option<u32>) {
    if let Some(value) = value {
        map.insert(key.to_string(), Value::Number(Number::from(value)));
    }
}

fn insert_u64(map: &mut Map<String, Value>, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        map.insert(key.to_string(), Value::Number(Number::from(value)));
    }
}
