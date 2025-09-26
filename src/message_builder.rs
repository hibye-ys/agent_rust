use serde_json::{Value, json};

use crate::prompts::PromptTemplate;

pub struct MessageBuilder<'a> {
    prompt: &'a PromptTemplate,
    system_override: Option<&'a str>,
}

impl<'a> MessageBuilder<'a> {
    pub fn new(prompt: &'a PromptTemplate) -> Self {
        Self {
            prompt,
            system_override: None,
        }
    }

    pub fn with_system_override(mut self, override_text: Option<&'a str>) -> Self {
        self.system_override = override_text;
        self
    }

    pub fn build(self, user_input: &str) -> Vec<Value> {
        let mut messages = self.prompt.to_message_values();
        if let Some(override_text) = self.system_override {
            if let Some(existing_system) = messages.iter_mut().find(|message| {
                message
                    .get("role")
                    .and_then(Value::as_str)
                    .map(|role| role == "system")
                    .unwrap_or(false)
            }) {
                if let Some(object) = existing_system.as_object_mut() {
                    object.insert(
                        "content".to_string(),
                        Value::Array(vec![json!({
                            "type": "text",
                            "text": override_text,
                        })]),
                    );
                }
            } else {
                messages.insert(
                    0,
                    json!({
                        "role": "system",
                        "content": [ { "type": "text", "text": override_text } ],
                    }),
                );
            }
        }

        messages.push(json!({
            "role": "user",
            "content": [ { "type": "text", "text": user_input } ],
        }));
        messages
    }
}
