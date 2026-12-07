# Codex Account-Quota Limit Badge — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show a compact account-quota badge in the sidebar footer (`56% · сброс через 3ч 12м · prolite`), driven by the `x-codex-*` headers the relay already receives, with a disk cache so it renders before the first message.

**Architecture:** The Rust relay parses `x-codex-*` headers into a `LimitInfo` struct and broadcasts it on a `tokio::sync::broadcast` channel. A forwarder spawned in the Tauri `setup` hook turns each snapshot into a `codex:limit` frontend event and persists it to `~/.tokenicode/limit.json`. The frontend hydrates from the cache on startup and stays live via the event, rendering a compact badge that recomputes its reset countdown every 30s.

**Tech Stack:** Rust (Tauri 2, axum 0.8, reqwest 0.12, tokio broadcast), TypeScript/React 19, Zustand 5, Vitest 4.

## Global Constraints

- **Base tree:** the working tree already contains uncommitted codex work (header logging in `upstream.rs`, tool-cap/translate fixes). **Do not start from a clean checkout of `HEAD`** — either commit that in-progress work first, or execute on the current working tree. Never commit the unrelated dirty files while committing a task's files (stage only the listed paths).
- Rust crate is `tokenicode_lib`; `cargo` commands run from `src-tauri/` (no workspace root Cargo.toml).
- Frontend tests run with `npx vitest run <path>` (no `test` script in package.json); vitest `environment: 'node'` — no jsdom, so test pure logic only, not React rendering.
- Typecheck with `npx tsc --noEmit`.
- Rust field names are `snake_case`; serde `rename_all = "camelCase"` maps them to camelCase JSON, which the TS `LimitInfo` mirrors.
- `LimitInfo` must be `Clone` (required by `broadcast::Sender::send` and `emit_to_frontend`).
- Every git commit message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- The feature is best-effort: any failure path must silently no-op, never disturb the chat stream.

---

### Task 1: Rust — `LimitInfo` struct and header parser

**Files:**
- Create: `src-tauri/src/codex/limits.rs`
- Modify: `src-tauri/src/codex/mod.rs`

**Interfaces:**
- Produces: `codex::limits::LimitInfo` (pub struct, `#[derive(Clone, Debug, Default, Serialize, Deserialize)]`, `#[serde(rename_all = "camelCase")]`) and `codex::limits::parse(headers: &axum::http::HeaderMap) -> Option<LimitInfo>`. `parse` returns `None` when the map has no `x-codex-*` header at all; a malformed value makes its field `None`.

- [ ] **Step 1: Declare the module**

In `src-tauri/src/codex/mod.rs`, add `pub mod limits;` (alphabetical, before `pub mod models;`):

```rust
pub mod limits;
pub mod models;
```

- [ ] **Step 2: Write the module with its unit tests**

Create `src-tauri/src/codex/limits.rs`:

```rust
use axum::http::HeaderMap;

/// Account-quota snapshot parsed from the `x-codex-*` response headers the
/// upstream Codex endpoint returns on every response. All fields optional so a
/// missing or malformed header degrades to `None` rather than failing.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitInfo {
    pub plan_type: Option<String>,
    pub active_limit: Option<String>,
    pub primary_used_percent: Option<f32>,
    pub primary_reset_at: Option<i64>,
    pub primary_reset_after_seconds: Option<u64>,
    pub primary_window_minutes: Option<u64>,
    pub secondary_used_percent: Option<f32>,
    pub secondary_reset_at: Option<i64>,
    pub secondary_window_minutes: Option<u64>,
    pub credits_has_credits: Option<bool>,
    pub credits_balance: Option<f64>,
    pub credits_unlimited: Option<bool>,
}

fn text(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn value<T: std::str::FromStr>(headers: &HeaderMap, name: &str) -> Option<T> {
    headers.get(name)?.to_str().ok()?.trim().parse::<T>().ok()
}

/// Parse `x-codex-*` headers. Returns `None` when the response carries no such
/// headers at all (e.g. a non-Codex upstream) so the UI keeps its last value.
pub fn parse(headers: &HeaderMap) -> Option<LimitInfo> {
    if !headers.iter().any(|(k, _)| k.as_str().starts_with("x-codex")) {
        return None;
    }
    Some(LimitInfo {
        plan_type: text(headers, "x-codex-plan-type"),
        active_limit: text(headers, "x-codex-active-limit"),
        primary_used_percent: value(headers, "x-codex-primary-used-percent"),
        primary_reset_at: value(headers, "x-codex-primary-reset-at"),
        primary_reset_after_seconds: value(headers, "x-codex-primary-reset-after-seconds"),
        primary_window_minutes: value(headers, "x-codex-primary-window-minutes"),
        secondary_used_percent: value(headers, "x-codex-secondary-used-percent"),
        secondary_reset_at: value(headers, "x-codex-secondary-reset-at"),
        secondary_window_minutes: value(headers, "x-codex-secondary-window-minutes"),
        credits_has_credits: value(headers, "x-codex-credits-has-credits"),
        credits_balance: value(headers, "x-codex-credits-balance"),
        credits_unlimited: value(headers, "x-codex-credits-unlimited"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderName, HeaderValue};

    fn map(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            m.insert(HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v).unwrap());
        }
        m
    }

    #[test]
    fn parses_full_header_set() {
        let m = map(&[
            ("x-codex-plan-type", "prolite"),
            ("x-codex-active-limit", "premium"),
            ("x-codex-primary-used-percent", "56"),
            ("x-codex-primary-reset-at", "1733500000"),
            ("x-codex-primary-reset-after-seconds", "7200"),
            ("x-codex-credits-has-credits", "true"),
            ("x-codex-credits-balance", "12.50"),
        ]);
        let info = parse(&m).unwrap();
        assert_eq!(info.plan_type.as_deref(), Some("prolite"));
        assert_eq!(info.active_limit.as_deref(), Some("premium"));
        assert_eq!(info.primary_used_percent, Some(56.0));
        assert_eq!(info.primary_reset_at, Some(1733500000));
        assert_eq!(info.primary_reset_after_seconds, Some(7200));
        assert_eq!(info.credits_has_credits, Some(true));
        assert_eq!(info.credits_balance, Some(12.5));
    }

    #[test]
    fn returns_none_without_codex_headers() {
        let m = map(&[("content-type", "text/event-stream")]);
        assert!(parse(&m).is_none());
    }

    #[test]
    fn malformed_values_are_none_not_errors() {
        let m = map(&[("x-codex-primary-used-percent", "not-a-number")]);
        let info = parse(&m).unwrap();
        assert_eq!(info.primary_used_percent, None);
    }

    #[test]
    fn roundtrips_through_json() {
        let m = map(&[
            ("x-codex-plan-type", "prolite"),
            ("x-codex-primary-used-percent", "56"),
            ("x-codex-primary-reset-at", "1733500000"),
        ]);
        let info = parse(&m).unwrap();
        let json = serde_json::to_string(&info).unwrap();
        let back: LimitInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(back.plan_type.as_deref(), Some("prolite"));
        assert_eq!(back.primary_used_percent, Some(56.0));
        assert_eq!(back.primary_reset_at, Some(1733500000));
    }
}
```

- [ ] **Step 3: Run the tests**

Run: `cd src-tauri && cargo test codex::limits`
Expected: 4 tests pass.

- [ ] **Step 4: Commit**

```bash
cd src-tauri && cargo test codex::limits
cd .. && git add src-tauri/src/codex/limits.rs src-tauri/src/codex/mod.rs
git commit -m "feat(codex): parse x-codex limit headers into LimitInfo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Rust — surface the snapshot through the relay

**Files:**
- Modify: `src-tauri/src/codex/upstream.rs`
- Modify: `src-tauri/src/codex/relay.rs`

**Interfaces:**
- Consumes: `codex::limits::{LimitInfo, parse}` (Task 1).
- Produces: `upstream::send(client, endpoint, auth, body) -> Result<(reqwest::Response, Option<LimitInfo>), &'static str>`; `CodexBridge::subscribe(&self) -> tokio::sync::broadcast::Receiver<LimitInfo>`.

- [ ] **Step 1: Return the parsed snapshot from `upstream::send`**

In `src-tauri/src/codex/upstream.rs`, add the import and change the signature/return:

```rust
use super::limits;
use super::oauth::OAuth;
```

```rust
pub(super) async fn send(client: &Client, endpoint: &str, auth: &OAuth, mut body: Value) -> Result<(Response, Option<limits::LimitInfo>), &'static str> {
    let credentials = auth.upstream_credentials().await?;
    body["stream"] = true.into();
    body["store"] = false.into();
    let mut request = client.post(endpoint).bearer_auth(credentials.access)
        .header("originator", "claude-code-shell")
        .header("User-Agent", "claude-code-shell/0.1");
    if let Some(account) = credentials.account { request = request.header("ChatGPT-Account-ID", account); }
    if let Some(region) = credentials.residency { request = request.header("x-openai-internal-codex-residency", region); }
    let response = request.json(&body).send().await.map_err(|_| "codex_upstream_error")?;
    log::info!("[relay] upstream status={}", response.status());
    for (k, v) in response.headers() {
        let k = k.as_str();
        if k.starts_with("x-codex") || k == "content-type" { log::info!("[relay] header {}: {:?}", k, v); }
    }
    let limit = limits::parse(response.headers());
    if !response.status().is_success() { return Err("codex_upstream_error"); }
    Ok((response, limit))
}
```

- [ ] **Step 2: Add the broadcast channel to `Transport` and `CodexBridge`**

In `src-tauri/src/codex/relay.rs`, update the imports and the structs:

```rust
use super::{limits::LimitInfo, models, oauth::OAuth, sse, translate_request, translate_stream::{Projection, FullResponse}, upstream};
use tokio::{net::TcpListener, sync::{broadcast, OnceCell}, task::JoinHandle};
```

```rust
#[derive(Clone)]
struct Transport { oauth: Arc<OAuth>, http: reqwest::Client, routes: Routes, endpoint: Arc<str>, limit_tx: broadcast::Sender<LimitInfo> }
struct Listener { url: String, task: JoinHandle<()> }
impl Drop for Listener { fn drop(&mut self) { self.task.abort(); } }
pub struct CodexBridge { transport: Transport, listener: OnceCell<Listener>, limit_tx: broadcast::Sender<LimitInfo> }
```

Update `CodexBridge::new` and add `subscribe`:

```rust
    pub fn new(oauth: Arc<OAuth>) -> Result<Self, &'static str> {
        let (limit_tx, _) = broadcast::channel(8);
        Ok(Self {
            transport: Transport { oauth, http: upstream::client()?, routes: Default::default(), endpoint: upstream::ENDPOINT.into(), limit_tx: limit_tx.clone() },
            listener: OnceCell::new(),
            limit_tx,
        })
    }
    pub fn subscribe(&self) -> broadcast::Receiver<LimitInfo> { self.limit_tx.subscribe() }
```

- [ ] **Step 3: Broadcast from the request handler**

In `handle()` in `src-tauri/src/codex/relay.rs`, replace the `upstream::send` call line:

```rust
    let response = upstream::send(&t.http, &t.endpoint, &t.oauth, translated).await.map_err(std::io::Error::other)?;
```

with:

```rust
    let (response, limit) = upstream::send(&t.http, &t.endpoint, &t.oauth, translated).await.map_err(std::io::Error::other)?;
    if let Some(info) = limit { let _ = t.limit_tx.send(info); }
```

- [ ] **Step 4: Extend the relay test to assert the broadcast**

In `src-tauri/src/codex/relay.rs` `#[cfg(test)] mod tests`, change the fake upstream's return so it carries the headers, subscribe before the message loop, and assert after it.

Change the fake handler's tail from:

```rust
            "event: response.output_text.delta\ndata: {\"delta\":\"hello\"}\n\n"
```

to:

```rust
            ([
                ("x-codex-primary-used-percent", "56"),
                ("x-codex-plan-type", "prolite"),
                ("x-codex-primary-reset-at", "1733500000"),
            ], "event: response.output_text.delta\ndata: {\"delta\":\"hello\"}\n\n")
```

Right after `let (a,b) = (a.unwrap(), b.unwrap());` and before the `let url = ...` line, add:

```rust
        let mut limit_rx = bridge.subscribe();
```

And right before `server.abort();` add:

```rust
        let limit = limit_rx.recv().await.expect("a limit snapshot is broadcast");
        assert_eq!(limit.primary_used_percent, Some(56.0));
        assert_eq!(limit.plan_type.as_deref(), Some("prolite"));
        assert_eq!(limit.primary_reset_at, Some(1733500000));
```

- [ ] **Step 5: Run the relay tests**

Run: `cd src-tauri && cargo test codex::relay`
Expected: `relay_auth_and_response_formats` passes (now also asserting the broadcast).

- [ ] **Step 6: Commit**

```bash
cd src-tauri && cargo test codex::relay
cd .. && git add src-tauri/src/codex/upstream.rs src-tauri/src/codex/relay.rs
git commit -m "feat(codex): broadcast account-quota snapshot from relay

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Rust — emit `codex:limit` event and cache to disk

**Files:**
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `CodexBridge::subscribe()` (Task 2); `tokenicode_data_path` and `emit_to_frontend` already in `lib.rs`.
- Produces: Tauri command `get_codex_limit() -> Result<Option<codex::limits::LimitInfo>, String>`; event `codex:limit` with a `LimitInfo` payload; cache file `~/.tokenicode/limit.json`.

- [ ] **Step 1: Add the `get_codex_limit` command**

In `src-tauri/src/lib.rs`, insert after the `codex_auth_status` command (currently around line 1088):

```rust
#[tauri::command]
async fn get_codex_limit() -> Result<Option<codex::limits::LimitInfo>, String> {
    let path = tokenicode_data_path("limit.json")?;
    if !path.exists() { return Ok(None); }
    let content = std::fs::read_to_string(&path).map_err(|e| format!("Failed to read codex limit: {}", e))?;
    Ok(serde_json::from_str::<codex::limits::LimitInfo>(&content).ok())
}
```

- [ ] **Step 2: Add the setup-hook forwarder**

In `src-tauri/src/lib.rs`, inside the `.setup(|app| { ... })` closure, insert after the `#[cfg(debug_assertions)]` test-harness block and before the `#[cfg(not(desktop))] let _ = app;` line (around line 8583):

```rust
            // Forward Codex account-quota snapshots from the relay to the UI and
            // persist the latest to ~/.tokenicode/limit.json (best-effort).
            if let Ok(runtime) = codex_runtime() {
                let handle = app.handle().clone();
                let mut rx = runtime.1.subscribe();
                tauri::async_runtime::spawn(async move {
                    while let Ok(info) = rx.recv().await {
                        let _ = emit_to_frontend(&handle, "codex:limit", &info);
                        if let Ok(json) = serde_json::to_string(&info) {
                            if let Ok(path) = tokenicode_data_path("limit.json") {
                                let _ = std::fs::write(path, json);
                            }
                        }
                    }
                });
            }
```

- [ ] **Step 3: Register the command**

In the `tauri::generate_handler![...]` list in `src-tauri/src/lib.rs`, add `get_codex_limit,` on its own line right after `codex_auth_status,`:

```rust
            codex_start_login,
            codex_auth_status,
            get_codex_limit,
            load_providers,
```

- [ ] **Step 4: Build and run the Rust test suite**

Run: `cd src-tauri && cargo build && cargo test`
Expected: build succeeds (no unused/type errors) and all existing tests pass.

- [ ] **Step 5: Commit**

```bash
cd src-tauri && cargo build && cargo test
cd .. && git add src-tauri/src/lib.rs
git commit -m "feat(codex): emit codex:limit and cache snapshot to disk

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Frontend — `LimitInfo` type and pure helpers

**Files:**
- Create: `src/lib/codex-limit.ts`
- Test: `src/__tests__/codex-limit.test.ts`

**Interfaces:**
- Produces: `LimitInfo` (TS interface, camelCase), `resetRemainingParts(limit: LimitInfo, now: number) -> { hours: number; minutes: number } | null`, `limitTone(percent: number) -> 'ok' | 'warn' | 'danger'`.

- [ ] **Step 1: Write the failing test**

Create `src/__tests__/codex-limit.test.ts`:

```ts
import { describe, it, expect } from 'vitest';
import { limitTone, resetRemainingParts } from '../lib/codex-limit';

describe('resetRemainingParts', () => {
  it('computes hours+minutes from primaryResetAt (epoch seconds)', () => {
    const limit = { primaryResetAt: 2000 }; // 2000s
    const now = 1000 * 1000; // 1000s in ms
    expect(resetRemainingParts(limit, now)).toEqual({ hours: 0, minutes: 16 });
  });

  it('falls back to primaryResetAfterSeconds when no absolute reset', () => {
    const limit = { primaryResetAfterSeconds: 7200 };
    const now = 10 * 1000; // 10s in ms
    const r = resetRemainingParts(limit, now);
    expect(r).not.toBeNull();
    expect(r!.hours).toBe(2);
    expect(r!.minutes).toBe(0);
  });

  it('returns 0:00 when the window has already elapsed', () => {
    const limit = { primaryResetAt: 1000 };
    const now = 2000 * 1000; // 2000s in ms
    expect(resetRemainingParts(limit, now)).toEqual({ hours: 0, minutes: 0 });
  });

  it('returns null when no reset info is present', () => {
    expect(resetRemainingParts({}, Date.now())).toBeNull();
  });
});

describe('limitTone', () => {
  it('maps thresholds: <80 ok, 80–95 warn, >95 danger', () => {
    expect(limitTone(79.9)).toBe('ok');
    expect(limitTone(80)).toBe('warn');
    expect(limitTone(95)).toBe('warn');
    expect(limitTone(95.1)).toBe('danger');
  });
});
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `npx vitest run src/__tests__/codex-limit.test.ts`
Expected: FAIL — module `../lib/codex-limit` not found.

- [ ] **Step 3: Write the implementation**

Create `src/lib/codex-limit.ts`:

```ts
// Codex account-quota snapshot, mirroring the Rust `LimitInfo` (serde camelCase).
export interface LimitInfo {
  planType?: string | null;
  activeLimit?: string | null;
  primaryUsedPercent?: number | null;
  primaryResetAt?: number | null;
  primaryResetAfterSeconds?: number | null;
  primaryWindowMinutes?: number | null;
  secondaryUsedPercent?: number | null;
  secondaryResetAt?: number | null;
  secondaryWindowMinutes?: number | null;
  creditsHasCredits?: boolean | null;
  creditsBalance?: number | null;
  creditsUnlimited?: boolean | null;
}

export interface ResetRemaining {
  hours: number;
  minutes: number;
}

/** Remaining time until the primary window resets. `now` is epoch milliseconds,
 *  `primaryResetAt` epoch seconds, `primaryResetAfterSeconds` a relative fallback.
 *  Returns `null` when no reset info exists, `{0,0}` when it already elapsed. */
export function resetRemainingParts(limit: LimitInfo, now: number): ResetRemaining | null {
  const resetAt =
    limit.primaryResetAt ??
    (limit.primaryResetAfterSeconds != null ? now / 1000 + limit.primaryResetAfterSeconds : null);
  if (resetAt == null) return null;
  const totalSeconds = resetAt - now / 1000;
  if (totalSeconds <= 0) return { hours: 0, minutes: 0 };
  return {
    hours: Math.floor(totalSeconds / 3600),
    minutes: Math.floor((totalSeconds % 3600) / 60),
  };
}

export type LimitTone = 'ok' | 'warn' | 'danger';

/** Threshold coloring matching the context-usage badge: <80 ok, 80–95 warn, >95 danger. */
export function limitTone(percent: number): LimitTone {
  if (percent < 80) return 'ok';
  if (percent <= 95) return 'warn';
  return 'danger';
}
```

- [ ] **Step 4: Run the test to verify it passes**

Run: `npx vitest run src/__tests__/codex-limit.test.ts`
Expected: PASS (6 assertions across 5 tests).

- [ ] **Step 5: Typecheck and commit**

```bash
npx tsc --noEmit
git add src/lib/codex-limit.ts src/__tests__/codex-limit.test.ts
git commit -m "feat(ui): add codex limit helpers (reset countdown + tone)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Frontend — bridge methods for the limit snapshot

**Files:**
- Modify: `src/lib/tauri-bridge.ts`

**Interfaces:**
- Consumes: `LimitInfo` from `src/lib/codex-limit` (Task 4).
- Produces: `bridge.getCodexLimit(): Promise<LimitInfo | null>` and `onCodexLimit(cb: (info: LimitInfo) => void): Promise<UnlistenFn>`.

- [ ] **Step 1: Import the type**

Add at the top of `src/lib/tauri-bridge.ts` (after the existing `listen` import):

```ts
import type { LimitInfo } from './codex-limit';
```

- [ ] **Step 2: Add the `getCodexLimit` method to the `bridge` object**

Inside the `export const bridge = { ... }` object, insert after the `saveSessionGroups` line (currently `saveSessionGroups: (data: unknown[]) => enqueueGroupSave(data),`):

```ts

  // Codex account-quota snapshot (cached to ~/.tokenicode/limit.json)
  getCodexLimit: () =>
    invoke<LimitInfo | null>('get_codex_limit').catch(() => null),
```

- [ ] **Step 3: Add the `onCodexLimit` listener**

Append at the end of the file (after `onFileChange`):

```ts

/** Listen for Codex account-quota snapshots emitted by the relay forwarder. */
export function onCodexLimit(
  callback: (info: LimitInfo) => void,
): Promise<UnlistenFn> {
  return listen<LimitInfo>('codex:limit', (event) => callback(event.payload));
}
```

- [ ] **Step 4: Typecheck and commit**

```bash
npx tsc --noEmit
git add src/lib/tauri-bridge.ts
git commit -m "feat(ui): expose getCodexLimit + onCodexLimit in bridge

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Frontend — limit store with cache hydration

**Files:**
- Create: `src/stores/limitStore.ts`
- Test: `src/stores/__tests__/limitStore.test.ts`

**Interfaces:**
- Consumes: `bridge.getCodexLimit` and `onCodexLimit` (Task 5); `LimitInfo` (Task 4).
- Produces: `useLimitStore` (zustand store: `limit: LimitInfo | null`, `setLimit(info)`), and `initLimitTracking(): Promise<void>` (hydrates from cache, subscribes once to live events).

- [ ] **Step 1: Write the failing test**

Create `src/stores/__tests__/limitStore.test.ts`:

```ts
import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('../../lib/tauri-bridge', () => ({
  bridge: { getCodexLimit: vi.fn() },
  onCodexLimit: vi.fn(),
}));

import { bridge } from '../../lib/tauri-bridge';
import { useLimitStore, initLimitTracking } from '../limitStore';

describe('limitStore', () => {
  beforeEach(() => {
    useLimitStore.setState({ limit: null });
    vi.clearAllMocks();
  });

  it('setLimit stores the snapshot', () => {
    useLimitStore.getState().setLimit({ primaryUsedPercent: 42 });
    expect(useLimitStore.getState().limit?.primaryUsedPercent).toBe(42);
  });

  it('hydrates from cache on init', async () => {
    (bridge.getCodexLimit as ReturnType<typeof vi.fn>).mockResolvedValue({ planType: 'prolite', primaryUsedPercent: 56 });
    await initLimitTracking();
    expect(useLimitStore.getState().limit?.primaryUsedPercent).toBe(56);
  });

  it('tolerates a missing cache', async () => {
    (bridge.getCodexLimit as ReturnType<typeof vi.fn>).mockResolvedValue(null);
    await initLimitTracking();
    expect(useLimitStore.getState().limit).toBeNull();
  });
});
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `npx vitest run src/stores/__tests__/limitStore.test.ts`
Expected: FAIL — module `../limitStore` not found.

- [ ] **Step 3: Write the implementation**

Create `src/stores/limitStore.ts`:

```ts
import { create } from 'zustand';
import { bridge, onCodexLimit } from '../lib/tauri-bridge';
import type { LimitInfo } from '../lib/codex-limit';

interface LimitState {
  limit: LimitInfo | null;
  setLimit: (info: LimitInfo) => void;
}

export const useLimitStore = create<LimitState>()((set) => ({
  limit: null,
  setLimit: (info) => set({ limit: info }),
}));

let subscribed = false;

/** Hydrate from the cached ~/.tokenicode/limit.json, then keep the store live on
 *  every `codex:limit` event. Safe to call on every mount — the subscription is
 *  registered once, hydration re-reads the cache. */
export async function initLimitTracking(): Promise<void> {
  try {
    const cached = await bridge.getCodexLimit();
    if (cached) useLimitStore.setState({ limit: cached });
  } catch { /* best-effort */ }
  if (!subscribed) {
    subscribed = true;
    onCodexLimit((info) => useLimitStore.setState({ limit: info }));
  }
}
```

- [ ] **Step 4: Run the test to verify it passes**

Run: `npx vitest run src/stores/__tests__/limitStore.test.ts`
Expected: PASS (3 tests).

- [ ] **Step 5: Typecheck and commit**

```bash
npx tsc --noEmit
git add src/stores/limitStore.ts src/stores/__tests__/limitStore.test.ts
git commit -m "feat(ui): add limit store with cache hydration

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Frontend — badge component, sidebar mount, i18n

**Files:**
- Create: `src/components/layout/LimitBadge.tsx`
- Modify: `src/components/layout/Sidebar.tsx`
- Modify: `src/lib/i18n.ts`

**Interfaces:**
- Consumes: `useLimitStore`, `initLimitTracking` (Task 6); `limitTone`, `resetRemainingParts` (Task 4); `useT` (i18n).

- [ ] **Step 1: Add i18n keys**

In `src/lib/i18n.ts`, in the `ru` block, insert after `'sidebar.systemMode': "Как в системе",`:

```ts
    // Codex limit badge
    'limit.resetsIn': 'сброс через',
    'limit.hours': 'ч',
    'limit.minutes': 'м',
```

In the `en` block, insert after `'sidebar.systemMode': 'System',`:

```ts
    // Codex limit badge
    'limit.resetsIn': 'resets in',
    'limit.hours': 'h',
    'limit.minutes': 'm',
```

- [ ] **Step 2: Create the badge component**

Create `src/components/layout/LimitBadge.tsx`:

```tsx
import { useEffect, useState } from 'react';
import { useLimitStore, initLimitTracking } from '../../stores/limitStore';
import { limitTone, resetRemainingParts } from '../../lib/codex-limit';
import { useT } from '../../lib/i18n';

const TONE_CLASS: Record<string, string> = {
  ok: 'text-green-500',
  warn: 'text-amber-500',
  danger: 'text-red-500',
};

export function LimitBadge() {
  const limit = useLimitStore((s) => s.limit);
  const t = useT();
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    initLimitTracking();
  }, []);

  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(id);
  }, []);

  if (!limit || limit.primaryUsedPercent == null) return null;

  const percent = limit.primaryUsedPercent;
  const tone = limitTone(percent);
  const remaining = resetRemainingParts(limit, now);

  const parts = [`${Math.round(percent)}%`];
  if (remaining) {
    const dur = remaining.hours > 0
      ? `${remaining.hours}${t('limit.hours')} ${remaining.minutes}${t('limit.minutes')}`
      : `${remaining.minutes}${t('limit.minutes')}`;
    parts.push(`${t('limit.resetsIn')} ${dur}`);
  }
  if (limit.planType) parts.push(limit.planType);

  const detail: string[] = [];
  if (limit.activeLimit) detail.push(`limit: ${limit.activeLimit}`);
  if (limit.secondaryUsedPercent != null) detail.push(`secondary: ${Math.round(limit.secondaryUsedPercent)}%`);
  if (limit.creditsBalance != null) detail.push(`credits: $${limit.creditsBalance.toFixed(2)}`);

  return (
    <div
      className="w-full flex items-center px-3 py-1 text-[11px] text-text-muted"
      title={detail.length ? detail.join(' · ') : undefined}
      data-testid="codex-limit-badge"
    >
      <span className={`font-medium ${TONE_CLASS[tone]}`}>{parts.join(' · ')}</span>
    </div>
  );
}
```

- [ ] **Step 3: Mount the badge in the sidebar footer**

In `src/components/layout/Sidebar.tsx`, add the import after the `useT` import:

```ts
import { LimitBadge } from './LimitBadge';
```

And inside the footer `<div className="pt-3 mt-3 border-t border-border-subtle px-3">` (around line 96), insert `<LimitBadge />` immediately before the settings `<button onClick={toggleSettings}`:

```tsx
      {/* Footer */}
      <div className="pt-3 mt-3 border-t border-border-subtle px-3">
        <LimitBadge />
        <button onClick={toggleSettings}
```

- [ ] **Step 4: Typecheck and run the full frontend test suite**

```bash
npx tsc --noEmit
npx vitest run
```
Expected: tsc clean; all frontend tests pass (including Tasks 4 and 6 tests).

- [ ] **Step 5: Commit**

```bash
git add src/components/layout/LimitBadge.tsx src/components/layout/Sidebar.tsx src/lib/i18n.ts
git commit -m "feat(ui): show account-quota badge in sidebar footer

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Verification (end-to-end, manual)

After all tasks, run the app (`pnpm dev` / `pnpm tauri dev`) and confirm:

1. Send a Codex message (provider with `auth: "oauth"`); after the turn the sidebar footer shows `56% · сброс через … · prolite` (value depends on the live account).
2. Restart the app; the badge shows the cached value before any message is sent.
3. Watch `~/.tokenicode/limit.json` update after each Codex turn.
4. A non-Codex provider leaves the badge hidden (no `x-codex-*` headers → no snapshot → no badge).
