# Rust Backend Project Layout vs FastAPI

이 문서는 FastAPI 백엔드에서 주로 쓰던 디렉터리 구조를 바탕으로, Axum 기반 Rust 백엔드를 어떻게 구성하면 좋은지 비교해 설명합니다.

## Rust 기본 구조 제안
```text
src/
  main.rs            # 엔트리 포인트: 라우터 조립, 서버 실행
  lib.rs             # 재사용 모듈 집합 (선택)
  routes/
    mod.rs           # 하위 라우터 등록 및 merge
    chatbot.rs       # 엔드포인트/핸들러 정의
  handlers/          # HTTP 핸들러를 라우터와 분리하고 싶을 때
  services/
    mod.rs
    chatbot.rs       # 비즈니스 로직, 외부 API 연동
  domain/
    conversation.rs  # 엔티티/DTO/밸리데이션
  infrastructure/
    openai.rs        # 외부 클라이언트
    db.rs            # 데이터베이스 커넥션/쿼리 래퍼
  config.rs          # 환경설정 로딩 (`serde`, `config`)
  error.rs           # `thiserror` 기반 에러 타입

tests/
  chatbot_happy_path.rs  # 통합 테스트 (Axum Router oneshot)
```

## FastAPI 대비 차이점
- `app.py`에 모든 객체를 두던 FastAPI와 달리, Rust는 모듈 시스템을 활용해 파일별로 `mod`, `pub use`를 선언하며 컴파일 단계에서 구조를 고정합니다.
- FastAPI `routers/`, `services/`, `db/` 조직과 동일한 역할을 하되, Rust에서는 `services/`가 주로 동기/비동기 trait 구현과 구조체를 포함하고, 외부 의존은 `infrastructure/`에서 관리합니다.
- Pydantic 모델 대신 `serde` 파생(`#[derive(Serialize, Deserialize)]`)을 사용하고, 도메인 규칙이 복잡해질 경우 `domain/` 모듈에 타입과 밸리데이션 로직을 둡니다.
- FastAPI의 DI 컨테이너 대신 `AppState` 구조체를 통해 의존성을 주입하고, `axum::Extension` 또는 `Router::with_state`로 공유합니다.

## 폴더 매핑 가이드
- FastAPI `routers/` → Rust `routes/` 혹은 `handlers/` + `routes/` 조합.
- FastAPI `services/` → Rust `services/` (trait 기반 비즈니스 로직), 경우에 따라 별도 크레이트로 분리.
- FastAPI `db/` (CRUD) → Rust `infrastructure/db.rs` 또는 `repository/` 디렉터리, `sqlx`, `sea-orm` 등 크레이트와 함께 사용.
- FastAPI `core/` (설정/AI 모듈/유틸) → Rust `config.rs`, `domain/`, `infrastructure/openai.rs`. 반복 유틸은 `src/utils/`로 분리 가능.
- FastAPI `auth/` → Rust `auth/` 모듈을 따로 두고, 미들웨어(`tower::Layer`)나 라우터 가드를 통해 인증 처리.

## 확장 패턴
- 프로젝트가 커지면 Cargo workspace로 분리해 `backend/`, `core/`, `clients/` 같은 크레이트를 구성하면 빌드와 테스트가 빨라집니다.
- 공통 타입/서비스는 `lib.rs`에 두고 `pub use`로 외부에 노출하거나, 별도 크레이트를 만들어 다른 실행 바이너리(예: CLI, 배치 작업)와 공유할 수 있습니다.
- 통합 테스트는 `tests/` 디렉터리에 시나리오 단위 파일을 만들어 Axum 라우터를 직접 호출하고, 외부 의존성은 `tower::Service`나 mock 서버로 대체합니다.

## 정리
FastAPI에서 사용하던 역할 분리는 Rust에서도 그대로 적용할 수 있습니다. 다만 Rust는 컴파일 타임 모듈 선언과 trait 중심 로직 분리를 선호하므로, 파일마다 명시적으로 `mod`, `use`를 정리하고 상태 주입을 `AppState`에 집중시키면 유지보수가 쉬워집니다.
