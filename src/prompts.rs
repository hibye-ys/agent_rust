use std::{collections::HashMap, fs, path::Path, sync::Arc};

use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
pub struct PromptTemplate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub description: Option<String>,
    #[serde(default)]
    pub messages: Vec<PromptMessage>,
    #[serde(skip)]
    pub key: String,
}

impl PromptTemplate {
    pub fn to_message_values(&self) -> Vec<Value> {
        self.messages.iter().map(|m| m.to_value()).collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct PromptMessage {
    pub role: String,
    #[serde(default)]
    pub content: Vec<Value>,
    #[serde(default)]
    pub text: Option<String>,
}

impl PromptMessage {
    fn to_value(&self) -> Value {
        if !self.content.is_empty() {
            Value::Object(
                [
                    ("role".to_string(), Value::String(self.role.clone())),
                    ("content".to_string(), Value::Array(self.content.clone())),
                ]
                .into_iter()
                .collect(),
            )
        } else if let Some(text) = &self.text {
            serde_json::json!({
                "role": self.role,
                "content": [ { "type": "text", "text": text } ],
            })
        } else {
            serde_json::json!({
                "role": self.role,
                "content": [ { "type": "text", "text": "" } ],
            })
        }
    }
}

#[derive(Clone)]
pub struct PromptStore {
    prompts: Arc<HashMap<String, PromptTemplate>>,
    default_key: Arc<String>,
}

impl PromptStore {
    pub fn load_from_dir(path: impl AsRef<Path>) -> Result<Self> {
        let mut prompts = HashMap::new();
        let mut default_key: Option<String> = None;
        let path = path.as_ref();

        for entry in fs::read_dir(path)
            .with_context(|| format!("failed to list prompts directory at {}", path.display()))?
        {
            let entry = entry?;
            let entry_path = entry.path();
            if !is_yaml(&entry_path) {
                continue;
            }
            let contents = fs::read_to_string(&entry_path).with_context(|| {
                format!("failed to read prompt file at {}", entry_path.display())
            })?;
            let mut template: PromptTemplate =
                serde_yaml::from_str(&contents).with_context(|| {
                    format!("failed to parse YAML prompt at {}", entry_path.display())
                })?;
            let key = template
                .name
                .clone()
                .or_else(|| file_stem(&entry_path))
                .ok_or_else(|| anyhow!("prompt file {:?} is missing a name", entry_path))?;
            template.key = key.clone();
            if default_key.is_none() {
                default_key = Some(key.clone());
            }
            prompts.insert(key, template);
        }

        if prompts.is_empty() {
            anyhow::bail!("no prompts found in directory {}", path.display());
        }

        let default_key = prompts
            .contains_key("default")
            .then(|| "default".to_string())
            .or(default_key)
            .expect("default prompt must exist");

        Ok(PromptStore {
            prompts: Arc::new(prompts),
            default_key: Arc::new(default_key),
        })
    }

    pub fn get(&self, key: &str) -> Option<PromptTemplate> {
        self.prompts.get(key).cloned()
    }

    pub fn default_key(&self) -> &str {
        self.default_key.as_ref()
    }
}

fn is_yaml(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("yml" | "yaml")
    )
}

fn file_stem(path: &Path) -> Option<String> {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(|s| s.to_string())
}
