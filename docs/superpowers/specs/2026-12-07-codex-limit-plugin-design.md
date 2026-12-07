# Плагин показа лимита аккаунта Codex (tokenicode)

- **Дата:** 2026-12-07
- **Статус:** утверждён, готов к планированию
- **Тема:** компактный индикатор остатка квоты Codex-аккаунта в футере сайдбара

## Контекст и цель

Релей уже получает от апстрима Codex заголовки `x-codex-*` и логирует их в
`upstream.rs`, но не отдаёт в UI. Нужен компактный бейдж, который показывает
остаток квоты аккаунта (как в Hermes): `% использовано · сброс через N · тип
плана`. Это **не** про контекстное окно (его уже показывает `ContextUsageBadge`),
а про квоту плана аккаунта.

## Scope

**Входит:**
- Парсинг заголовков `x-codex-*` в структуру `LimitInfo`.
- Проброс значения из relay в UI через Tauri-событие `codex:limit`.
- Кэш последнего значения в `~/.tokenicode/limit.json` для показа при старте.
- Компактный бейдж в футере сайдбара + клиентский отсчёт до сброса.

**Не входит (YAGNI):**
- Полная панель «как Hermes» (вторичное окно, credits — только в tooltip).
- Активный запрос `/usage` к Codex-бэкенду (ни на старте, ни поллингом).
- Погашение reset-credits, любые write-операции квоты.
- Периодический поллинг.

## Модель данных

`struct LimitInfo` (`#[derive(Clone, Serialize, Deserialize)]` — `Clone` нужен для
`broadcast::Sender::send` и `emit_to_frontend`; все поля `Option`):

| Поле | Источник (заголовок) |
|---|---|
| `plan_type` | `x-codex-plan-type` |
| `active_limit` | `x-codex-active-limit` |
| `primary_used_percent: f32` | `x-codex-primary-used-percent` |
| `primary_reset_at: i64` | `x-codex-primary-reset-at` |
| `primary_reset_after_seconds: u64` | `x-codex-primary-reset-after-seconds` |
| `primary_window_minutes: u64` | `x-codex-primary-window-minutes` |
| `secondary_used_percent: f32` | `x-codex-secondary-used-percent` |
| `secondary_reset_at: i64` | `x-codex-secondary-reset-at` |
| `secondary_window_minutes: u64` | `x-codex-secondary-window-minutes` |
| `credits_has_credits: bool` | `x-codex-credits-has-credits` |
| `credits_balance: f64` | `x-codex-credits-balance` |
| `credits_unlimited: bool` | `x-codex-credits-unlimited` |

`parse(headers) -> Option<LimitInfo>` возвращает `None`, если нет ни одного
значимого `x-codex-*` заголовка.

## Компоненты

### Rust (backend)

- **`src-tauri/src/codex/limits.rs` (новый)** — `LimitInfo` + `parse`; и
  `pub mod limits;` в `src-tauri/src/codex/mod.rs`.
- **`src-tauri/src/codex/upstream.rs`** — `send(...)` теперь возвращает
  `Result<(Response, Option<LimitInfo>), &'static str>`.
- **`src-tauri/src/codex/relay.rs`** — `Transport` и `CodexBridge` получают
  `broadcast::Sender<LimitInfo>`; `CodexBridge::new` создаёт канал; `handle()`
  после успешного ответа `let _ = tx.send(info)`. Тесты не ломаются: канал
  создаётся и в тестах, просто никуда не уходит.
- **`src-tauri/src/lib.rs`** —
  - в `setup`-хуке (есть `AppHandle`) подписаться на канал и спавнить форвардер:
    на каждый `LimitInfo` → `emit_to_frontend("codex:limit", …)` + запись
    `tokenicode_data_path("limit.json")`;
  - новая команда `get_codex_limit() -> Option<LimitInfo>` (читает кэш).

### Frontend (TypeScript/React)

- **`src/stores/limitStore.ts` (новый, zustand)** — `limit`, `setLimit()`,
  вычисляемый `resetLabel`, `hydrate()` на старте.
- **`src/lib/tauri-bridge.ts`** — `getCodexLimit()` + `onCodexLimit(cb)`
  (`listen<LimitInfo>("codex:limit", …)`).
- **`src/components/layout/`** — новый `LimitBadge.tsx`, монтируется в футер
  сайдбара.
- Таймер: `setInterval` раз в 30с пересчитывает `resetLabel`.

## Поток данных

1. Сообщение → CLI → relay `/v1/messages` → `handle()` → `upstream::send()`.
2. Апстрим отвечает → `send` парсит `x-codex-*` → `(Response, Option<LimitInfo>)`.
3. `handle()` пишет `LimitInfo` в broadcast-канал.
4. Форвардер из `setup`: `emit_to_frontend("codex:limit", info)` + запись
   `~/.tokenicode/limit.json`.
5. Фронт `onCodexLimit` → `limitStore.setLimit(info)` → бейдж перерисовывается.
6. При старте `hydrate()` → `get_codex_limit()` → кэш → бейдж сразу показывает
   последнее значение до первого сообщения.

## Обработка ошибок

Фича best-effort — на поток чата не влияет.

- Каждое поле парсится отдельно; кривое значение → `None`, краха нет.
- Нет значимых заголовков → `parse` = `None` → ни события, ни записи на диск.
- Канал переполнен → `send` = `Err` → `let _ =` игнор; следующее сообщение обновит.
- Отказ чтения/записи `limit.json` → `Ok(None)` / `let _ =`.
- Форвардер: `while let Ok(info) = rx.recv().await` — при закрытии канала тихо
  завершается.
- Нет `reset_at`, есть `reset_after_seconds` → `now + reset_after_seconds`.
  Нет обоих → бейдж показывает только `%` и план.

## UI-спека

- Бейдж: `56% · сброс через 3ч 12м · prolite`.
- Отсчёт: `3ч 12м` / `47м`; `reset_at` в прошлом → `0м`.
- Пороговые цвета как у context-usage: `<80` зелёный, `80–95` янтарный, `>95`
  красный; нет данных → бейдж скрыт.
- Детали (secondary/credits) — в нативном `title`-тултипе, без попапа.

## Тестирование

- Rust `limits.rs`: `parse` на полном наборе заголовков, частичном, мусоре,
  пустом (→ `None`).
- Расширить тест `relay.rs`: фейковый апстрим добавляет
  `x-codex-primary-used-percent`; подписка на канал до отправки, проверка, что
  `LimitInfo` дошёл.
- Фронт (vitest): `limitStore` — `setLimit` + детерминированный `resetLabel` от
  фиксированного `reset_at`; 3 состояния бейджа (нет данных / норма / >95%).
- Ручная проверка: отправить codex-сообщение → бейдж обновился; перезапуск →
  бейдж с кэшем до первого сообщения.
