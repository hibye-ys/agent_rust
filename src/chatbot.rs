//! Minimal Axum server exposing POST /chatbot that calls OpenAI GPT‑5 (Responses API).
//!
//! This version factors the OpenAI interaction into dedicated modules:
//! - `config`: loads a YAML file describing all Responses API parameters, including tools,
//!   structured output, and retry/fallback behaviour.
//! - `prompts`: loads reusable system prompts from `prompts/*.yaml`.
//! - `message_builder`: combines the selected prompt with the incoming user message into the
//!   format expected by the Responses API.
//! - `openai`: wraps reqwest with retry and fallback logic before invoking the API.
//!
//! Run with:
//!   ```bash
//!   OPENAI_API_KEY=... cargo run --bin tutorials
//!   ```
//! Send a request:
//!   ```bash
//!   curl -s -X POST http://127.0.0.1:3000/chatbot \
//!     -H 'Content-Type: application/json' \
//!     -d '{"message":"rust에서 retry 패턴을 어떻게 구현해?"}' | jq
//!   ```

mod config;
mod message_builder;
mod openai;
mod prompts;

use crate::message_builder::MessageBuilder;
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use dotenvy::dotenv;
use serde::{Deserialize, Serialize};
use std::{env, net::SocketAddr};
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
struct AppState {
    client: openai::OpenAiClient,
    prompt_store: prompts::PromptStore,
    default_prompt_key: String,
}

#[derive(Deserialize)]
struct ChatRequest {
    message: String,
    #[serde(default)]
    system: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    prompt: Option<String>,
}

#[derive(Serialize)]
struct ChatResponse {
    reply: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let openai_api_key =
        env::var("OPENAI_API_KEY").map_err(|_| anyhow::anyhow!("OPENAI_API_KEY not set"))?;
    let openai_org = env::var("OPENAI_ORG").ok();

    let http = reqwest::Client::builder().build()?;
    let responses_config = config::ResponsesConfig::from_path("config/responses.yaml")?;
    let prompt_store = prompts::PromptStore::load_from_dir("prompts")?;
    let default_prompt_key = prompt_store.default_key().to_string();
    let client = openai::OpenAiClient::new(http, openai_api_key, openai_org, responses_config);

    let state = AppState {
        client,
        prompt_store,
        default_prompt_key,
    };

    let app = Router::new()
        .route("/chatbot", post(chatbot))
        .with_state(state);

    let addr: SocketAddr = "127.0.0.1:3000".parse()?;
    let listener = TcpListener::bind(addr).await?;
    let actual_addr = listener.local_addr()?;
    tracing::info!("listening on http://{actual_addr}");

    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

async fn chatbot(
    State(state): State<AppState>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, (StatusCode, String)> {
    let prompt_key = req.prompt.as_deref().unwrap_or(&state.default_prompt_key);
    let prompt = state.prompt_store.get(prompt_key).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            format!("unknown prompt '{prompt_key}'"),
        )
    })?;

    let builder = MessageBuilder::new(&prompt).with_system_override(req.system.as_deref());
    let messages = builder.build(&req.message);

    let response = state
        .client
        .chat(messages, req.model.clone())
        .await
        .map_err(|err| {
            (
                StatusCode::BAD_GATEWAY,
                format!("OpenAI request failed: {err}"),
            )
        })?;

    let reply = openai::extract_primary_text(&response)
        .unwrap_or_else(|| format!("(No output_text) Raw: {}", response));

    Ok(Json(ChatResponse { reply }))
}
