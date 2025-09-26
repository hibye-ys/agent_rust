# OpenAI Responses 설정 개요

`config/responses.yaml` 파일은 OpenAI Responses API 호출에 전달할 모든 주요 파라미터를 선언적으로
관리합니다. 서버는 부팅 시 이 설정을 읽어 `OpenAiClient`에 주입하고, 각 요청마다 시스템 프롬프트와
유저 입력을 결합한 메시지를 설정과 함께 모델에게 전달합니다.

## 지원 파라미터

아래 표는 현재 설정 파일에서 지원하는 주요 옵션과 의미입니다.

| 필드 | 설명 |
| --- | --- |
| `model` | 사용할 기본 모델. 예: `gpt-5.5-mini`, `gpt-5-mini` |
| `temperature` | 확률적 샘플링 온도 (0.0–2.0 권장) |
| `top_p` | nucleus sampling 비율. `temperature`와 함께 사용 |
| `max_output_tokens` | 응답으로 허용할 최대 토큰 수 |
| `frequency_penalty` / `presence_penalty` | 토큰 반복을 제어하는 페널티 값 |
| `seed` | 재현 가능한 샘플링을 위한 난수 시드 |
| `stop` | 응답 생성을 중단시킬 토큰 시퀀스 배열 |
| `metadata` | 호출 컨텍스트를 전달하는 자유형 JSON 객체 |
| `parallel_tool_calls` | 툴 호출을 병렬로 허용할지 여부 |
| `tools` | function/tool 정의 배열. 각 항목은 Responses API `tools` 규격과 동일한 JSON |
| `tool_choice` | `auto`, `required` 또는 특정 툴을 지정하는 선택 규칙 |
| `response_format` | `json_schema` 등 구조화된 출력 지시. 스키마는 JSON Schema 문법을 따름 |
| `reasoning` | `effort` 등 모델의 추론 강도를 조절하는 값 |
| `modalities` | 텍스트, 오디오 등 원하는 출력 채널 배열 |
| `logprobs` / `top_logprobs` | 토큰별 로그확률 반환 여부와 개수 |
| `stream` | 서버-전송 이벤트 기반 스트리밍 활성화 여부 |
| `retry.max_attempts` / `retry.delay_ms` | 실패 시 재시도 횟수와 지연(ms). 지연은 선형 백오프에 사용 |
| `fallback` | 1차 모델 실패 시 사용할 대체 설정(모델, 파라미터, 재시도 전략 포함) |

## 프롬프트 관리

시스템 프롬프트는 `prompts/*.yaml` 파일로 분리되어 있습니다. 각 파일은 다음 필드를 포함합니다.

```yaml
name: default
messages:
  - role: system
    text: |
      ...
```

- `name` 값이 HTTP 요청의 `prompt` 필드에서 사용됩니다.
- `messages[].text` 또는 `messages[].content`를 사용해 Responses API가 요구하는 메시지 포맷을 구성할
  수 있습니다.

요청 시 별도의 `prompt`를 지정하지 않으면 `default` 템플릿이 선택됩니다. 필요하다면 동일한 디렉터리에
여러 YAML 파일을 추가하고, HTTP 요청에서 `"prompt": "creative"`처럼 선택적으로 지정하면 됩니다.
