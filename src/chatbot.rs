//! Minimal Axum server exposing POST /chatbot that calls OpenAI GPT‑5 (Responses API).
//!
//! ──────────────────────────────────────────────────────────────────────────────
//! 이 파일은 "러스트를 하나도 모른다"는 가정으로, 거의 모든 라인에 주석을 달았습니다.
//!
//! 목표
//! 1) 로컬에서 HTTP 서버를 띄운다 (Axum 사용)
//! 2) POST /chatbot 엔드포인트에서 사용자의 메시지를 받아 OpenAI Responses API 호출
//! 3) 모델의 답변(텍스트)을 JSON으로 반환
//!
//! 필요한 라이브러리들(Cargo.toml의 [dependencies] 섹션에 추가):
//! axum = { version = "0.7", features = ["macros", "json"] }
//! tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
//! serde = { version = "1", features = ["derive"] }
//! serde_json = "1"
//! reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }
//! tracing = "0.1"
//! tracing-subscriber = { version = "0.3", features = ["env-filter"] }
//! dotenvy = "0.15"        # (선택) .env 파일에서 환경변수 읽기
//! anyhow = "1"           # (권장) 에러를 간단히 다루는 헬퍼 크레이트
//!
//! 실행 전 준비:
//!   echo 'OPENAI_API_KEY=sk-...' > .env        # OpenAI 키를 환경변수로 설정
//!   # (조직이 있으면) echo 'OPENAI_ORG=org_...' >> .env
//!
//! 실행:
//!   RUST_LOG=info cargo run
//!
//! 테스트(다른 터미널에서):
//!   curl -s -X POST http://127.0.0.1:3000/chatbot \
//!     -H 'Content-Type: application/json' \
//!     -d '{"message":"러스트와 파이썬의 차이를 간단히 비교해줘"}' | jq
//!
//! 참고:
//! - 이 파일은 단일 바이너리 예제입니다. 일반적인 프로젝트에서는 파일명을 src/main.rs 로 두세요.
//! - 본문의 주석은 "개념 → 코드" 순으로 매우 장황합니다. 한번 읽고 나면 과감히 삭제/압축해도 됩니다.
//! ──────────────────────────────────────────────────────────────────────────────

/* ────────────────────────────────────────────────────────────────────────────
   0) use: 외부/표준 라이브러리에서 심볼(함수/타입 등)을 현재 파일로 가져옵니다.
   - axum: 러스트 생태계에서 널리 쓰이는 비동기 웹프레임워크 (express/fastapi 느낌)
   - dotenvy: .env 파일에서 환경변수 읽기
   - serde/serde_json: JSON 직렬화/역직렬화(=JSON ↔ 러스트 타입 변환)
   - reqwest: HTTP 클라이언트 (OpenAI API 호출에 사용)
   - std::env, std::net::SocketAddr: 표준 라이브러리(환경변수, 소켓주소)
   - tracing_subscriber: 로그 초기화(레벨/포맷 등)
   ────────────────────────────────────────────────────────────────────────────*/
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use dotenvy::dotenv;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{env, net::SocketAddr};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/* ────────────────────────────────────────────────────────────────────────────
   1) 상태 공유용 구조체(AppState)
   - 웹서버의 여러 핸들러에서 재사용할 리소스(HTTP 클라이언트, API 키 등)를 보관합니다.
   - #[derive(Clone)] : 이 타입을 .clone() 할 수 있게 자동 구현합니다.
     Axum은 상태를 내부적으로 복제해서 핸들러에 전달할 수 있어야 하므로 편의상 Clone을 둡니다.
   - struct 필드:
     * http: reqwest::Client — Keep-Alive/커넥션 풀 등을 갖춘 재사용 가능한 HTTP 클라이언트
     * openai_api_key: OpenAI 인증 토큰 (필수)
     * openai_org: OpenAI 조직 ID (선택)
   ────────────────────────────────────────────────────────────────────────────*/
#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    openai_api_key: String,
    openai_org: Option<String>, // Option<T> : 값이 있을 수도(None) 없을 수도(Some) 있는 타입
}

/* ────────────────────────────────────────────────────────────────────────────
   2) 요청/응답 바디 타입 정의
   - #[derive(Deserialize)] : JSON → Rust 타입으로 변환(역직렬화)
   - #[derive(Serialize)]   : Rust 타입 → JSON으로 변환(직렬화)
   - 필드 이름은 기본적으로 JSON 키와 1:1 매칭됩니다.
   ────────────────────────────────────────────────────────────────────────────*/
#[derive(Deserialize)]
struct ChatRequest {
    /// 사용자가 보낸 메시지(필수)
    message: String,
    /// 시스템 프롬프트(선택). 없으면 기본 안내문을 사용합니다.
    system: Option<String>,
    /// 사용할 모델명(선택). 기본값 "gpt-5". 가볍게 쓰려면 "gpt-5-mini".
    model: Option<String>,
}

#[derive(Serialize)]
struct ChatResponse {
    /// OpenAI 모델이 생성한 답변 텍스트
    reply: String,
}

/* ────────────────────────────────────────────────────────────────────────────
   3) 진입점(main 함수) + 비동기 런타임
   - #[tokio::main] : tokio 비동기 런타임을 자동 생성해줍니다.
     → Rust의 async/await 코드를 실행할 스레드풀/이벤트루프를 준비합니다.
   - anyhow::Result<()> : 에러를 한 타입으로 쉽게 감쌀 수 있게 해주는 크레이트(anyhow) 사용.
   - dotenv().ok() : .env 파일을 읽어 환경변수로 로드합니다(없어도 에러내지 않음).
   - tracing_subscriber: RUST_LOG=info 처럼 로그 레벨을 제어할 수 있게 초기화합니다.
   - env::var("KEY") : 환경변수 읽기. 실패 시 에러를 만들기 위해 anyhow::anyhow! 매크로 사용.
   - reqwest::Client::builder().build()? : 재사용 가능한 HTTP 클라이언트 생성.
   - Router::new().route(...).with_state(...): 라우터 설정 및 상태 주입.
   - Server::bind(...).serve(...).await : 127.0.0.1:3000 에 서버를 바인딩하고 실행.
   ────────────────────────────────────────────────────────────────────────────*/
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // .env 파일을 읽어 환경변수에 반영합니다. (없으면 조용히 무시)
    dotenv().ok();

    // 로그 설정: RUST_LOG 환경변수로 레벨을 제어합니다. (예: RUST_LOG=debug)
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // OPENAI_API_KEY 환경변수는 반드시 있어야 합니다.
    // map_err는 Result의 Err를 변환할 때 사용합니다.
    let openai_api_key =
        env::var("OPENAI_API_KEY").map_err(|_| anyhow::anyhow!("OPENAI_API_KEY not set"))?;

    // 조직 ID는 선택 사항입니다. 없으면 Ok(None)
    let openai_org = env::var("OPENAI_ORG").ok();

    // HTTP 클라이언트 생성. 하나만 만들어 여러 요청에서 재사용하는 게 성능상 유리합니다.
    let http = reqwest::Client::builder().build()?;

    // 위에서 만든 것들을 AppState에 담아 라우터에 주입합니다.
    let state = AppState {
        http,
        openai_api_key,
        openai_org,
    };

    // 라우터 구성:
    // - POST /chatbot → chatbot 핸들러로 연결
    // - with_state(state) : 위에서 만든 AppState를 모든 핸들러에서 사용할 수 있게 합니다.
    let app = Router::new()
        .route("/chatbot", post(chatbot))
        .with_state(state);

    // 서버를 127.0.0.1:3000 주소로 바인딩합니다.
    let addr: SocketAddr = "127.0.0.1:3000".parse()?;
    tracing::info!("listening on http://{addr}");

    // 서버 실행 (await는 비동기 작업이 끝날 때까지 기다립니다)
    axum::Server::bind(&addr).serve(app.into_make_service()).await?;
    Ok(())
}

/* ────────────────────────────────────────────────────────────────────────────
   4) 핸들러 함수(chatbot)
   - 시그니처 설명:
     * async fn: 비동기 함수입니다. 내부에서 .await 를 사용합니다.
     * State(state): Axum 제공 "추출자(Extractor)". 요청 컨텍스트에서 AppState를 꺼냅니다.
     * Json(req): 요청 바디(JSON)를 ChatRequest 타입으로 역직렬화하여 꺼냅니다.
     * 반환타입: Result<Json<ChatResponse>, (StatusCode, String)>
       - Ok(Json(...)) 이면 200 OK와 함께 JSON 바디를 돌려줍니다.
       - Err((StatusCode::..., "에러메시지")) 이면 해당 상태코드와 텍스트를 반환합니다.
   - 함수 동작 요약:
     1) 모델/시스템프롬프트 기본값 처리
     2) OpenAI Responses API 호출용 JSON 바디 구성(serde_json::json! 매크로)
     3) reqwest로 HTTP POST 실행
     4) 성공이면 JSON 파싱, output_text 우선 사용 (없으면 대체 경로)
     5) reply 텍스트를 ChatResponse로 감싸서 반환
   ────────────────────────────────────────────────────────────────────────────*/
async fn chatbot(
    // State 추출자로 AppState를 가져옵니다. (Arc 등 내부에서 안전히 공유됨)
    State(state): State<AppState>,
    // Json 추출자로 요청 바디를 ChatRequest로 파싱합니다. 실패 시 Axum이 400을 자동 반환.
    Json(req): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, (StatusCode, String)> {
    // req.model이 None이면 기본값 "gpt-5" 사용
    let model = req.model.unwrap_or_else(|| "gpt-5".to_string());

    // req.system이 None이면 기본 시스템 프롬프트 사용
    let system = req
        .system
        .unwrap_or_else(|| "You are a helpful assistant.".to_string());

    // OpenAI Responses API로 보낼 바디를 만듭니다.
    // json! 매크로: 러스트 문법으로 JSON을 직관적으로 작성할 수 있게 해줌.
    // 구조:
    // {
    //   "model": "gpt-5",
    //   "input": [
    //     { "role": "system", "content": [ { "type": "text", "text": "..."} ] },
    //     { "role": "user",   "content": [ { "type": "text", "text": "..."} ] }
    //   ]
    // }
    let body = json!({
        "model": model,
        "input": [
            {
                "role": "system",
                "content": [
                    { "type": "text", "text": system }
                ]
            },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": req.message }
                ]
            }
        ]
    });

    // reqwest로 HTTP 요청 객체를 만듭니다.
    // - Authorization 헤더에 Bearer 토큰을 넣어 인증합니다.
    // - Content-Type: application/json
    let mut request = state
        .http
        .post("https://api.openai.com/v1/responses")
        .header("Authorization", format!("Bearer {}", state.openai_api_key))
        .header("Content-Type", "application/json");

    // 조직이 있다면 헤더 추가 (선택)
    if let Some(org) = &state.openai_org {
        request = request.header("OpenAI-Organization", org);
    }

    // 실제로 HTTP POST를 보내고 응답을 기다립니다.
    // map_err(internal_error(...)) : reqwest::Error → (StatusCode, String) 으로 변환
    let resp = request
        .json(&body)
        .send()
        .await
        .map_err(internal_error("Failed to reach OpenAI"))?;

    // 성공 상태코드(200~299)가 아니면, 원문 텍스트를 읽어 에러로 반환합니다.
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err((
            StatusCode::BAD_GATEWAY,
            format!("OpenAI HTTP {status}: {text}"),
        ));
    }

    // 응답 바디를 JSON(Value)로 파싱합니다.
    let value: Value = resp
        .json()
        .await
        .map_err(internal_error("Failed to decode OpenAI JSON"))?;

    // Responses API는 편의 필드로 output_text를 제공할 수 있습니다.
    // 없을 경우를 대비해 output[0].content[0].text 경로도 시도합니다.
    let reply = value
        .get("output_text")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            value
                .get("output")
                .and_then(|o| o.get(0))
                .and_then(|o0| o0.get("content"))
                .and_then(|c| c.get(0))
                .and_then(|c0| c0.get("text"))
                .and_then(|t| t.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| {
            // 어느 경로에서도 텍스트를 못 찾았을 때를 대비한 최후의 수단(디버깅용)
            format!("(No output_text) Raw: {}", value)
        });

    // Ok(...) 를 반환하면 200 OK와 함께 JSON이 응답됩니다.
    Ok(Json(ChatResponse { reply }))
}

/* ────────────────────────────────────────────────────────────────────────────
   5) 에러 변환 헬퍼(고급 문법 살짝 체험)
   - fn internal_error(...) -> impl Fn(reqwest::Error) -> (StatusCode, String)
     * "클로저를 반환하는 함수"입니다.
     * 클로저(closure): 주변 환경의 변수/값을 캡처할 수 있는 익명 함수. 여기서는 msg를 캡처합니다.
   - move |e| { ... } : 클로저가 외부의 msg를 바깥에서 안으로 "이동(move)"해서 소유권을 가집니다.
   - 이 헬퍼의 효과: .map_err(internal_error("...")) 처럼, 중복되는 에러 처리 코드를 깔끔히 재사용.
   ────────────────────────────────────────────────────────────────────────────*/
fn internal_error(msg: &'static str) -> impl Fn(reqwest::Error) -> (StatusCode, String) {
    move |e| {
        // tracing::error! : 에러 레벨 로그 출력. 프로덕션에서 원인 추적에 유용.
        tracing::error!("{msg}: {e}");
        // (StatusCode, String) 튜플을 반환하면, 위의 핸들러 Result의 Err로 전파됩니다.
        (StatusCode::BAD_GATEWAY, format!("{msg}: {e}"))
    }
}

/* ────────────────────────────────────────────────────────────────────────────
   끝! 다음 단계 아이디어
   - 스트리밍(SSE): Responses API에 stream: true를 주고 서버에서 SSE로 중계하면
     사용자가 타이핑되듯 답변을 받을 수 있습니다.
   - 구조화 출력: 모델에게 JSON Schema를 주고, 엄밀한 JSON을 생성하게 할 수 있습니다.
   - CORS: 웹 프론트엔드에서 직접 호출한다면 tower-http의 CORS 레이어를 추가하세요.
   - 테스트: reqwest의 테스트 클라이언트나 axum::http::Request를 사용해 통합 테스트 작성 가능.
   - 에러 타입 정리: thiserror + anyhow 조합으로 도메인 에러를 더 깔끔하게 다룰 수 있습니다.
   ────────────────────────────────────────────────────────────────────────────*/