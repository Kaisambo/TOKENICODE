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

  it('counts down from primaryResetAfterSeconds anchored at receivedAtMs', () => {
    const limit = { primaryResetAfterSeconds: 7200, receivedAtMs: 1000 * 1000 };
    expect(resetRemainingParts(limit, 1000 * 1000)).toEqual({ hours: 2, minutes: 0 });
    expect(resetRemainingParts(limit, (1000 + 3600) * 1000)).toEqual({ hours: 1, minutes: 0 });
  });

  it('computes hours from primaryResetAt on the absolute path', () => {
    const limit = { primaryResetAt: 7200 };
    expect(resetRemainingParts(limit, 0)).toEqual({ hours: 2, minutes: 0 });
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
