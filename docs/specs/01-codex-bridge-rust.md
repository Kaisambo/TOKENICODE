# Спека 01 — Кодекс-мост в Rust (провайдер Codex через подписку)

## Цель

Добавить в Tokenicode провайдер **Codex** — доступ к OpenAI-моделям (`gpt-6.2-astra`, `gpt-6.2-sol`, `gpt-6-luna`) через **подписку ChatGPT** (OAuth), а не API-ключ. Для этого портировать Node-релей (Anthropic Messages ↔ Codex Responses) и OAuth в **Rust** нативно в `src-tauri`.

## Контекст (что уже есть)

- Провайдеры: `src/lib/provider-presets.ts` (`PresetProvider`: `id`, `name`, `baseUrl`, `apiFormat: 'anthropic'|'openai'`, `keyUrl`, маппинг `opus/sonnet/haiku`) + `src/stores/providerStore.ts`.
- Инъекция env: `src-tauri/src/env_manager.rs` (`ClaudeEnvConfig.extra: HashMap<String,String>` + `apply_to_command`), спавн CLI в `src-tauri/src/commands/claude_process.rs`.
- Релей **есть в Node** и проверен живьём — **порт-источник** (не менять, только читать):
  `C:/Users/local/Desktop/ObsidianVault/projects/claude-code-deepseek-desktop/backend/src/`
  - `relay/wire.ts`, `relay/translate-request.ts` (Anthropic→Responses), `relay/translate-stream.ts` (Responses-SSE→Anthropic-SSE), `relay/relay-server.ts` (loopback `/v1/messages`), `relay/models.ts` (маппинг моделей), `relay/router.ts` (KeyRegistry).
  - `providers/codex/oauth.ts` (device-code, стор токенов, рефреш, JWT→заголовки), `providers/codex/stream.ts` (Responses-клиент, SSE-парсер), `providers/codex/index.ts` (`createCodexProvider`).

## Подход

1. **Порт трансляции** — в `src-tauri/src/` новые модули: `codex/types.rs` (wire-типы), `codex/translate_request.rs`, `codex/translate_stream.rs`, `codex/models.rs`. Трансляция идентична Node-версии (включая фиксы: `store:false` + `stream:true`, `stop_reason: tool_use`, `call_id` из `item.call_id`, `response.incomplete`/`response.completed`).
2. **Порт OAuth** — `codex/oauth.rs`: device-code (`client_id=app_EMoamEEZ73f0CkXaXp7hrann`, issuer `https://auth.openai.com`, usercode→poll→exchange), стор токенов в `~/.tokenicode/codex-auth.json`, рефреш со skew 120с, JWT-claims → `ChatGPT-Account-ID` + `x-openai-internal-codex-residency`.
3. **Релей HTTP** — `codex/relay.rs`: loopback-сервер `/v1/messages` (Anthropic Messages API), на каждый запрос: авторизация по `x-api-key` (routing-ключ), парсинг запроса → `to_codex_request` → `POST https://chatgpt.com/backend-api/codex/responses` (Bearer OAuth-токен, `store:false`, `stream:true`) → SSE → `project_codex_stream` → Anthropic-SSE наружу. HTTP-стек — `axum`/`hyper`/`tiny_http` (на выбор; предпочтительно то, что уже в зависимостях, иначе обосновать).
4. **Интеграция в провайдер** — новый пресет `codex` в `provider-presets.ts` (`apiFormat` не нужен, это OAuth-режим), отдельный флаг `auth: 'oauth'`. При старте сессии с провайдером `codex`: запустить релей на `127.0.0.1:<порт>`, в `ClaudeEnvConfig.extra` положить `ANTHROPIC_BASE_URL=http://127.0.0.1:<порт>` + `ANTHROPIC_API_KEY=<routing-key>` (dummy, релей по нему маршрутизирует). Маппинг моделей: `opus→gpt-6.2-astra`, `sonnet→gpt-6.2-sol`, `haiku→gpt-6-luna`.
5. **Логин UI** — кнопка «Войти в Codex» в настройках провайдера: device-code (`verificationUri` + `userCode`), поллинг до результата, статус (loggedIn/accountId). Эндпоинты/команды Tauri для этого.

## Ключевые файлы

- Создать: `src-tauri/src/codex/{types.rs, translate_request.rs, translate_stream.rs, models.rs, oauth.rs, relay.rs, mod.rs}`.
- Изменить: `src-tauri/src/lib.rs` (команды codex + спавн релея), `src-tauri/src/env_manager.rs` (инъекция codex-env), `src-tauri/src/commands/claude_process.rs` (запуск релея для codex), `src/lib/provider-presets.ts`, `src/stores/providerStore.ts`, настройки провайдера (login UI).

## Критерии готовности

- Провайдер `codex` создаётся, OAuth-логин (device-code) сохраняет токен в `~/.tokenicode/codex-auth.json`.
- Сессия с `codex` спавнит CLI с `ANTHROPIC_BASE_URL` на локальный релей; модель `claude-opus-*` доходит до `gpt-6.2-astra`.
- Текстовый ответ и tool-use (`Read`) проходят через релей (см. Node-эталон).
- `cargo check` чисто; ручной smoke: «Новая сессия» → сообщение → ответ от Codex.

## Вне объёма

Пул аккаунтов, `service_tier`, `codex app-server`, OpenRouter, мультиаккаунт.
