# Repository Guidelines

## Project Structure & Module Organization
- `Cargo.toml` defines the Axum-based chatbot binary and pins OpenAI client deps.
- Runtime source lives in `src/chatbot.rs`; keep additional modules under `src/` and expose them with `mod` statements in `main.rs` once you split features.
- Config secrets (e.g., `OPENAI_API_KEY`) load via `.env`; never commit actual keys.

## Build, Test, and Development Commands
- `cargo check` validates the code graph quickly before heavier tasks.
- `RUST_LOG=info cargo run` starts the local server on `127.0.0.1:3000` using the Responses API.
- `curl -s -X POST http://127.0.0.1:3000/chatbot ... | jq` is the smoke test against the running service (see inline example in `src/chatbot.rs`).
- `cargo test` executes unit/integration tests once added; prefer running with `-- --nocapture` when debugging async handlers.

## Coding Style & Naming Conventions
- Follow default `rustfmt` formatting (`cargo fmt --all`) and clippy linting (`cargo clippy --all-targets --all-features`); treat warnings as errors.
- Use `snake_case` for functions/variables, `CamelCase` for types, and `SCREAMING_SNAKE_CASE` for env constants.
- Keep module files focused: request/response types in `*_dto.rs`, service logic in `*_service.rs`, and shared utilities under `src/utils/` when they appear.

## Testing Guidelines
- Prefer `#[tokio::test]` for async unit coverage and `axum::Router::oneshot` helpers for handler assertions.
- Store integration suites under `tests/` with file names describing the route, e.g., `tests/chatbot_happy_path.rs`.
- Aim for coverage across success, OpenAI failure, and malformed payload scenarios; mock external calls with `httpmock` or custom `tower::Service` implementations.

## Commit & Pull Request Guidelines
- Use imperative, concise subjects (`feat: add streaming chatbot router`) and include a short body when context is non-obvious.
- Before opening a PR, ensure `cargo fmt`, `cargo clippy`, and `cargo test` all pass and capture the output in the description.
- Reference related issues with `Closes #id`, document manual verification steps (curl snippets), and attach logs or screenshots when altering user-facing behavior.

## Environment & Security Notes
- Rotate `OPENAI_API_KEY` regularly and prefer `.env.example` for onboarding.
- Never log secrets; rely on `tracing` metadata for diagnostics and scrub sensitive payloads before emitting logs.
- When adding new endpoints, gate experimental features behind opt-in env flags to keep defaults safe.
