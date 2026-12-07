import { create } from 'zustand';
import { bridge, onCodexLimit } from '../lib/tauri-bridge';
import type { LimitInfo } from '../lib/codex-limit';

interface LimitState {
  limit: LimitInfo | null;
  setLimit: (info: LimitInfo) => void;
}

export const useLimitStore = create<LimitState>()((set) => ({
  limit: null,
  setLimit: (info) => set({ limit: { ...info, receivedAtMs: Date.now() } }),
}));

let subscribed = false;

/** Hydrate from the cached ~/.tokenicode/limit.json, then keep the store live on
 *  every `codex:limit` event. Safe to call on every mount — the subscription is
 *  registered once, hydration re-reads the cache. */
export async function initLimitTracking(): Promise<void> {
  try {
    const cached = await bridge.getCodexLimit();
    if (cached) useLimitStore.setState({ limit: { ...cached, receivedAtMs: Date.now() } });
  } catch { /* best-effort */ }
  if (!subscribed) {
    subscribed = true;
    onCodexLimit((info) => useLimitStore.setState({ limit: { ...info, receivedAtMs: Date.now() } }))
      .catch(() => { subscribed = false; });
  }
}
