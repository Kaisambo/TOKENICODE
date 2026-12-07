# TOKENICODE — форк OrbitAI

Десктопный клиент **Claude Code CLI** на Tauri 2 + React 19 с исправлениями
Codex-моста и MCP-плагинов.

- Upstream: [yiliqi78/TOKENICODE](https://github.com/yiliqi78/TOKENICODE)
- Этот форк: [Kaisambo/TOKENICODE](https://github.com/Kaisambo/TOKENICODE)
- Оригинальный upstream README: [README_UPSTREAM.md](README_UPSTREAM.md)
- Лицензия: Apache 2.0

## Что это

TOKENICODE оборачивает Claude Code CLI в нативный интерфейс: сессии, файлы,
разрешения, провайдеры и MCP-серверы. Приложение запускает `claude.exe` с
`--input-format stream-json --output-format stream-json` и подставляет свой
Codex-мост через `ANTHROPIC_BASE_URL`.

Этот форк используется для работы Claude Code на моделях OpenAI (через Codex)
и для плагинов OrbitAI: `orbitai-logs`, `orbitai-kaiten`, `orbitai-db`,
`orbitai-prompter`.

## Что изменено в форке

| Коммит | Изменение | Зачем |
|---|---|---|
| `b70706a` | `strip_descriptions` сохраняет параметр, который сам называется `description` | Раньше схема `Agent` теряла `properties.description`; модель не передавала его, и Claude Code падал с `InputValidationError: The required parameter 'description' is missing` |
| `30b16c1` | `drop_optional_isolation` убирает `isolation` из схемы `Agent`, отправляемой в Codex | OpenAI strict-режим делал `isolation` обязательным, а enum допускал только `worktree`/`remote`; для не-git проекта оба варианта падали |
| `a69cca1` | Плагинные MCP-серверы в per-session конфиге получают имя `plugin:<plugin>:<server>` | OAuth-токены в `~/.claude/.credentials.json` хранятся под этим именем; с простым `grafana` CLI не находил токен и получал `403` |
| `52f013d` | UI: кольцо остатка квоты Codex | Показывает `100 − primaryUsedPercent`, цвет по остатку, tooltip со сбросом и планом |

Подробности по каждой правке — в сообщениях коммитов и в `docs/superpowers/`.

## Требования

- Windows 10/11 x64 (проверялось на Windows 10 19045).
- Node.js 24+ и npm 11+.
- Rust stable (MSVC toolchain) и Windows SDK.
- WebView2 Evergreen.
- Для Kaiten: `uv` в `PATH` (launcher плагина запускается через `uv run`).

## Быстрый старт (dev)

```powershell
git clone https://github.com/Kaisambo/TOKENICODE.git
cd TOKENICODE
npm install
npm run tauri dev
```

`npm run tauri dev` сам запускает Vite через `beforeDevCommand` (`npm run dev`)
и открывает окно на `devUrl` `http://localhost:1420`. Если нужен только Vite
(например, для уже собранного exe), запустите `npm run dev` отдельно.

Если окно показывает «не удаётся открыть страницу», проверьте, что
`http://localhost:1420` отвечает.

## Production-сборка

```powershell
npm run tauri build
```

Команда запускает `beforeBuildCommand` (`npm run build`), собирает Rust release,
встраивает `dist` и создаёт:

- `src-tauri/target/release/tokenicode.exe`;
- `src-tauri/target/release/bundle/msi/*.msi`;
- `src-tauri/target/release/bundle/nsis/*-setup.exe`.

Если не задан `TAURI_SIGNING_PRIVATE_KEY`, сборка завершится с кодом 1 на шаге
подписи updater. Сам exe и бандлы при этом уже созданы.

Не используйте `cargo build --release` вместо `npm run tauri build`, если нужен
автономный exe: CLI Tauri прогоняет фронтенд-сборку и встраивание `dist`.
`cargo build` может дать бинарник, который в release-режиме всё равно открывает
`localhost:1420` и требует запущенный Vite.

## Codex relay: встроенный или standalone

### Встроенный (используется по умолчанию)

- Код: `src-tauri/src/codex/`.
- Приложение поднимает Axum-сервер на случайном loopback-порту
  (`CodexBridge::acquire`), выдаёт `RouteLease` с ключом и подставляет
  `ANTHROPIC_BASE_URL`.
- OAuth-токены — в хранилище Tokenicode; эндпоинт — Codex upstream.
- `translate_request.rs`: обрезка описаний, cap инструментов 170, порядок
  built-in/MCP, сохранение `description`, удаление `isolation` у `Agent`.
- `translate_stream.rs`: Codex SSE → Anthropic SSE.
- Пишет диагностику: `~/.tokenicode/last-request.json` и
  `~/.tokenicode/last-codex-response.txt`.
- Парсит `x-codex-*` и отдаёт лимиты в UI.

Признак встроенного relay: в `~/.tokenicode/providers.json` у провайдера
`baseUrl` пустой, а сессия слушает случайный порт (например, `58283`).

### Standalone (не используется по умолчанию)

Отдельный Node-процесс из проекта `claude-code-deepseek-desktop`:

```text
backend/tests/live/codex-relay-standalone.mjs
```

Слушает `127.0.0.1:49748`, ключ и порт — в `projects/tokenicode/.codex-relay.json`.
У него собственное OAuth-хранилище (`ClaudeCodeDeepSeekDesktop/codex-auth.json`)
и нет cap инструментов, парсинга лимитов и наших schema-фиксов. Чтобы Tokenicode
пошёл через него, нужно выставить `baseUrl: "http://127.0.0.1:49748"` и `apiKey`
из `.codex-relay.json`, затем перезапустить приложение. Перед этим перенесите
фиксы `drop_optional_isolation` и namespacing в standalone.

## MCP-плагины

### Как Tokenicode собирает MCP-конфиг

Claude Code запускается с:

```text
--strict-mcp-config --mcp-config C:\Users\<user>\.tokenicode\mcp-session-<id>.json
```

`build_mcp_scratch_config` (`src-tauri/src/lib.rs`) берёт `mcpServers` из
`~/.claude.json`, добавляет MCP-серверы включённых плагинов из
`~/.claude/settings.json` → `enabledPlugins` → `<plugin>/.mcp.json` и пишет
scratch-файл.

Плагинные серверы обязаны иметь имя:

```text
plugin:<plugin>:<server>
```

Именно под таким именем Claude Code хранит OAuth-токены в
`~/.claude/.credentials.json`. Пример для OAuth-плагина:

```text
plugin:orbitai-logs:grafana|a5c3ce77...
```

Если использовать простое `grafana`, CLI считает сервер новым, не находит токен
и обращается к Grafana без авторизации → `403`.

### orbitai-logs (Grafana) — 403

Проверьте:

1. В свежем `~/.tokenicode/mcp-session-*.json` сервер называется
   `plugin:orbitai-logs:grafana`, а не `grafana`.
2. В `~/.claude/.credentials.json` есть запись `plugin:orbitai-logs:grafana`
   с `accessToken`/`refreshToken`.
3. В `~/.claude/mcp-needs-auth-cache.json` нет свежей записи `grafana` (простое
   имя — признак старого scratch-конфига).

Если токена нет или он не обновляется, откройте обычный Claude CLI и выполните
`/mcp` → авторизуйте `grafana`, затем откройте новую сессию Tokenicode.

### Kaiten — нет инструментов / ошибка записи

`.mcp.json` Kaiten использует:

```json
"ORBITAI_KAITEN_CONFIG_TOKEN": "${user_config.kaiten_token}"
```

Desktop-приложение не видит plugin setting (issue
[anthropics/claude-code#89749](https://github.com/anthropics/claude-code/issues/89749)),
поэтому Tokenicode подставляет пустую строку. Launcher Kaiten ищет ключ в порядке:

1. настройка плагина `kaiten_token`;
2. системное хранилище учётных данных: имя `orbitai-kaiten`, пользователь `token`;
3. переменная окружения `ORBITAI_KAITEN_TOKEN`.

Рекомендуемый путь — хранилище. Windows:

```powershell
cmdkey /generic:orbitai-kaiten /user:token /pass:<KAITEN_API_KEY>
```

Или GUI: Win+R → `control /name Microsoft.CredentialManager` → Учётные данные
Windows → Добавить общие учётные данные → адрес `orbitai-kaiten`, пользователь
`token`, пароль — API-ключ.

После добавления откройте новую сессию Tokenicode. Launcher подхватит ключ из
хранилища, даже если `${user_config.kaiten_token}` пустой.

Также проверьте, что `uv` доступен процессу Tokenicode: launcher запускается как
`uv run --no-project --quiet .../kaiten_launcher.py`. Если приложение запущено из
Explorer и не видит `uv` из WinGet, добавьте путь к `uv` в `PATH` или запускайте
Tokenicode из окружения, где `uv` доступен.

### Диагностика MCP

- `~/.tokenicode/mcp-session-*.json` — что реально получил CLI;
- `~/.claude/mcp-needs-auth-cache.json` — какие серверы CLI считает
  неавторизованными;
- `~/.claude/.credentials.json` — OAuth-токены (не публикуйте файл);
- `~/.tokenicode/last-request.json` — последний запрос к Codex;
- `~/.tokenicode/last-codex-response.txt` — сырой ответ Codex.

### Несколько запущенных экземпляров

Проверка:

```powershell
Get-Process tokenicode | Select Id,StartTime,MainWindowTitle,Path
Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'claude.exe' } |
  Select ProcessId,ParentProcessId,CommandLine
```

Старые окна и их `claude.exe` с `--mcp-config ...\.tokenicode\mcp-session-...`
лучше закрыть, чтобы не путать сессии и порты.

## Известные ограничения

- `Agent` больше не получает `isolation` из переведённой схемы. Worktree/remote
  изоляция через `Agent` недоступна; используйте скилл `using-git-worktrees` или
  отдельный worktree вручную.
- `${user_config.*}` в плагинных MCP по-прежнему обнуляется; для таких плагинов
  нужен Credential Manager или env-переменная.
- Standalone relay не содержит schema-фиксов; при переключении на него сначала
  перенесите `drop_optional_isolation` и namespacing.
- Форк локальный/экспериментальный; upstream PR не предполагается.

## Структура репозитория

```text
src/                         React-фронтенд (Vite)
src-tauri/src/               Rust-приложение
  codex/                     встроенный Codex relay
    translate_request.rs     Anthropic → Codex, схемы инструментов
    translate_stream.rs      Codex SSE → Anthropic SSE
    relay.rs                 Axum-сервер, RouteLease, лимиты
  commands/claude_process.rs запуск Claude CLI
  commands/cli_resolver.rs   поиск claude.exe (pin → PATH → .local/bin)
  env_manager.rs             очистка env перед запуском CLI
  lib.rs                     MCP scratch config, плагины, сессии
src-tauri/tauri.conf.json    devUrl / frontendDist / сборка
docs/superpowers/            спеки и планы локальных изменений
```

## Проверки

```powershell
npx tsc --noEmit
npx vitest run
cargo test --manifest-path src-tauri/Cargo.toml
```

Точечные тесты для наших правок:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml translate_request
cargo test --manifest-path src-tauri/Cargo.toml plugin_mcp_key
```

## Ссылки

- Upstream TOKENICODE: https://github.com/yiliqi78/TOKENICODE
- Форк: https://github.com/Kaisambo/TOKENICODE
- Superpowers с model-agnostic контрактом:
  https://github.com/Kaisambo/superpowers-model-agnostic
