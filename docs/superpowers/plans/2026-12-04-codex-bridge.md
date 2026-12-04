# Codex Bridge Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Подключить подписку ChatGPT к двум путям запуска CLI в Tokenicode через встроенный Rust-мост.

**Architecture:** Чистое преобразование JSON и SSE отделено от сетевого транспорта. Общий Tauri state владеет OAuth-клиентом и loopback listener; дочерний процесс владеет своим временным маршрутом.

**Tech Stack:** Rust, Tokio, serde_json, reqwest 0.12, axum для входящего HTTP, Tauri 2, React/TypeScript, pnpm.

## Global Constraints

- Эталон только для чтения: `C:/Users/local/Desktop/ObsidianVault/projects/claude-code-deepseek-desktop/backend`. Основная спецификация поведения: `docs/superpowers/specs/2026-12-04-codex-bridge-design.md`.
- `stream:false` — точная семантика `relay-server.ts:46–53`, не расширять ответ. Upstream всегда `stream:true`, `store:false`.
- Один аккаунт, несколько одновременных CLI. Bind только `127.0.0.1:0`. OAuth-файл `~/.tokenicode/codex-auth.json`, refresh skew 120 секунд. Токены не помещать в env CLI, логи, React, фикстуры или providers.json.
- Выполнять команды из корня worktree. Все Rust-тесты ниже: `cargo test --manifest-path src-tauri/Cargo.toml --lib <фильтр>`. Сначала запускать новый тест на RED, затем менять реализацию и повторять ту же команду; ошибка окружения не считается RED.

---

### 1. Модель и запрос

Файлы: `src-tauri/src/lib.rs` (объявить `mod codex`), новые `src-tauri/src/codex/{mod,models,translate_request}.rs`, `src-tauri/tests/fixtures/codex/request/`. Вход — входящий JSON, алиас CLI и optional override; выход — JSON для Responses до добавления `store:false` транспортом.

- [ ] Зафиксировать SHA `git -C ../claude-code-deepseek-desktop rev-parse HEAD` (из основного checkout либо указать абсолютный путь) и наличие локальных изменений у исходных файлов. Сохранить ожидаемые JSON из `parseAnthropicRequest` → `resolveCodexModel` → `toCodexRequest` на синтетических примерах. Не копировать запросы из логов.
- [ ] В `models.rs` проверить `assert_eq!(resolve_model("claude-opus-4", None), Ok("gpt-6.2-astra"));`, `assert_eq!(resolve_model("gpt-6-luna", None), Ok("gpt-6.2-sol"));` и недопустимый override. Реализовать `resolve_model(incoming: &str, override_model: Option<&str>) -> Result<&'static str, &'static str>` с приоритетом непустого override, затем case-insensitive opus, haiku, иначе Sol.
- [ ] В `translate_request.rs` проверить `translate(body: &Value, model: &str) -> Result<Value, &'static str>` на строковом и составном system, неизвестных блоках, `max_tokens`, последовательности текст/tool_use/tool_result и tool_choice. Сверять полный объект, включая отсутствие опциональных полей. Строку `function_call.arguments` сверять отдельно: JSON.stringify сохраняет порядок ключей; не допускать пересортировки serde_json при разборе входа.
- [ ] Запустить фильтр `codex::`; все тесты слоя должны проходить без Tauri state, HTTP и учётной записи.

### 2. Проекция ответа и non-stream

Файлы: новые `src-tauri/src/codex/{translate_stream,sse}.rs`, `src-tauri/tests/fixtures/codex/stream/`. Граница: `Decoder::push(&mut self, bytes: &[u8])` выдаёт законченные события; `Projection::push(&mut self, event: Value) -> Vec<Value>` и `Projection::finish(&mut self) -> Vec<Value>` работают без сети.

- [ ] Записать ожидаемые события `projectCodexStream` для text, Read, двух tool calls, max_output_tokens после tool_use, пустого входа и EOF без terminal. Сравнить массивы целиком, заменяя исключительно сгенерированные ID стабильными маркерами с сохранением идентичности.
- [ ] Реализовать буфер байтов до `\n\n`, `event:`/несколько `data:` строк по `stream.ts`, парсинг JSON и игнорирование незаконченного хвоста. Прогнать один и тот же кадр с разрезом в каждой позиции, в том числе внутри многобайтного символа.
- [ ] Портировать состояние `started/index/blockType/sawToolUse/stopReason`; не генерировать `message_stop` при ошибке транспорта. В `non_stream_message(model: &str, text: String) -> Value` проверить полный JSON на tool-only: `assert_eq!(non_stream_message("m",String::new()), serde_json::json!({"id":"msg_1","type":"message","role":"assistant","model":"m","content":[{"type":"text","text":""}],"stop_reason":"end_turn","usage":{"input_tokens":0,"output_tokens":0}}));`.
- [ ] Запустить фильтры `codex::sse` и `codex::translate_stream`. Проверить первый текстовый delta до окончания upstream, mixed stream в non-stream даёт только конкатенацию текста.

### 3. OAuth и безопасное хранение

Файлы: новые `src-tauri/src/codex/{oauth,token_store}.rs`; пример поведения — `backend/tests/core/codex-oauth.test.ts`, `backend/tests/transport/codex-auth.test.ts`. Интерфейсы для следующих этапов: `OAuth::start_login`, `OAuth::status`, `OAuth::upstream_credentials`. Только последняя функция возвращает access token внутреннему Rust-клиенту.

- [ ] С временной директорией и mock issuer проверить JSON для `/api/accounts/deviceauth/usercode`, polling `/api/accounts/deviceauth/token`, затем form POST `/oauth/token` с `code_verifier` и `redirect_uri=<issuer>/deviceauth/callback`. Зафиксировать pending → success, отказ exchange, deadline 15 минут и два одновременных старта → один flow.
- [ ] Реализовать device login по `oauth.ts:78–108`, poll не чаще выданного интервала (минимум 3 с, default 5 с), без перекрывающихся попыток. Для UI сериализовать только `verificationUri/userCode` и отдельно `loggedIn/pending/accountId/error`. Ошибки выдавать кодами, не сырой сетевой диагностикой.
- [ ] Тест фальшивых часов на exp = now + 120 и +121; параллельные потребители должны вызвать refresh один раз. При отсутствии нового refresh token сохранить старый. При ошибке обмена сохранить прежний файл. Проверить account и оба варианта residency, в том числе при отсутствии claims.
- [ ] Сохранить токены через приватный временный файл рядом с целевым, атомарно заменить его. Проверить повторное открытие и замену существующего файла на Windows, Unix mode 0600, Windows ACL без доступа других обычных пользователей. Запустить фильтры `codex::oauth` и `codex::token_store`.

### 4. Loopback и upstream

Файлы: новые `src-tauri/src/codex/{relay,upstream,routes}.rs`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`. Вход в runtime: `CodexBridge::acquire(profile_id, model_override)` асинхронно возвращает `RouteLease` с адресом и ключом; Drop отзывает маршрут. Для tests передавать mock upstream через Rust-конструктор, не через пользовательские URL или headers.

- [ ] Написать loopback-тест с подставным upstream: неверный метод → 404; неправильный ключ с битым JSON → 401; верный ключ с битым JSON → 400. Проверить путь с query, недопустимую модель, а также пустые тела ошибок. Не принимать стандартные ответы extractor/fallback axum за эквивалент Node.
- [ ] Зарегистрировать `POST /v1/messages`, проверять peer и ключ перед JSON; поднять listener один раз под синхронизацией. Ключ — `codex-` плюс 24 случайных байта в hex. Синхронно запустить два acquire: проверить одинаковый порт и разные ключи A/B. Открыть SSE по B, получить первый текстовый delta и удерживать второй на барьере mock upstream. Выполнить Drop A; новый запрос со старым ключом A обязан вернуть 401. Снять барьер: на том же соединении B без переподключения должны прийти второй delta и message_stop.
- [ ] В upstream собрать Bearer, account/residency при наличии, originator/User-Agent ровно как `stream.ts`; `store:false` добавлять в последний момент. Не пересылать routing key. Для streaming выставить SSE-заголовки до чтения upstream, отдавать события по мере чтения, не ставить между соединениями неограниченную очередь. Drop тела прекращает чтение upstream. Для JSON собирать только текст, при ошибке до выдачи JSON вернуть 500.
- [ ] Запустить фильтр `codex::relay` с искусственной задержкой второго чанка, ошибкой и закрытием сокета. Проверить разрыв SSE вместо `message_stop`, отсутствие буферизации и освобождение активных потоков при завершении приложения.

### 5. Два запуска CLI и совместимость профилей

Файлы: `src-tauri/src/lib.rs` (`ApiProvider`, `resolve_provider_env`, `start_claude_session`, `generate_session_title`, регистрация состояния и команд); `src-tauri/src/commands/claude_process.rs` (владение lease); `src-tauri/src/env_manager.rs` (проверки итогового env).

- [ ] Добавить backward-compatible optional `auth` в Rust/TS; загрузить старую запись без auth в тесте. Испытать выбор Codex при UUID-профиле, пустом baseUrl и изменённом display name. Определять режим по сохранённой метке, не по имени.
- [ ] Выделить общую асинхронную подготовку запуска, возвращающую env, capabilities и optional lease. Codex явно third-party, разрешены partial messages, выключен native thinking effort. Проверять итоговую команду с конфликтующими extra_env, inherited Bearer, пустым URL и прокси: ключ и URL из lease, Bearer удалён, localhost исключён из прокси без потери остальных исключений.
- [ ] Привязать lease к фактическому процессу, а не только session ID: kill, нормальный выход, неудачный spawn, перезапуск с тем же ID. У title CLI держать lease до выхода one-shot. В тесте на два CLI проверить фактический upstream model: Opus → Astra, заголовок Haiku → Luna; откат одного не лишает маршрута другой процесс.
- [ ] Выполнить `cargo test --manifest-path src-tauri/Cargo.toml --lib` и `cargo check --manifest-path src-tauri/Cargo.toml --locked`; старые профили продолжают использовать прежний путь.

### 6. Настройки и сквозной smoke

Файлы: `src/lib/provider-presets.ts`, `src/stores/providerStore.ts`, `src/components/settings/{AddProviderMenu,ProviderForm}.tsx`, `src/lib/tauri-bridge.ts`; команды `codex_start_login` и `codex_auth_status` в `src-tauri/src/lib.rs`.

- [ ] Добавить пресет с `apiFormat: 'anthropic'`, `auth: 'oauth'`; обеспечить сохранение метки при создании/редактировании и чтении профиля. Обычная форма API key не меняется. Для Codex скрыть запрос ключа и обычную проверку соединения, показать состояние входа.
- [ ] Вызов `codex_start_login` показывает код и фиксированный адрес в браузере по нажатию. Пока pending — опрашивать только локальный `codex_auth_status`, остановить UI-таймер при размонтировании; фоновой device flow управляет Rust. После истечения кода снова доступна кнопка входа. Убедиться, что ни токен, ни verifier не попадают в IPC.
- [ ] Выполнить `pnpm exec tsc --noEmit`, `pnpm build` и всю Rust-suite. На реальном устройстве отдельно проверить «Новая сессия» → сообщение → Read безопасного файла → tool_result → продолжение → заголовок; повторный запуск после закрытия приложения не требует входа при валидном токене. Реальную подписку использует владелец, только после офлайн-проверок.
- [ ] В отчёте указать точные выполненные команды, статус каждого слоя и отдельно статус живого smoke. Не считать сборку или успешный mock подтверждением поддержки указанных моделей реальным аккаунтом.
