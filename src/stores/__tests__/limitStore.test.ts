import { describe, it, expect, beforeEach, vi } from 'vitest';

vi.mock('../../lib/tauri-bridge', () => ({
  bridge: { getCodexLimit: vi.fn() },
  onCodexLimit: vi.fn(() => Promise.resolve(() => {})),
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
