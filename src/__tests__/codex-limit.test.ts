import { describe, it, expect } from 'vitest';
import { remainingPercent, remainingTone, resetRemainingParts } from '../lib/codex-limit';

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

describe('remainingPercent', () => {
  it('returns 100 - used, clamped to 0..100', () => {
    expect(remainingPercent({ primaryUsedPercent: 56 })).toBe(44);
    expect(remainingPercent({ primaryUsedPercent: 0 })).toBe(100);
    expect(remainingPercent({ primaryUsedPercent: 100 })).toBe(0);
    expect(remainingPercent({ primaryUsedPercent: 130 })).toBe(0);
    expect(remainingPercent({ primaryUsedPercent: -10 })).toBe(100);
  });

  it('returns null without a used percent', () => {
    expect(remainingPercent({})).toBeNull();
    expect(remainingPercent({ primaryUsedPercent: null })).toBeNull();
  });
});

describe('remainingTone', () => {
  it('maps remaining: >=50 ok, 20-49 warn, <20 danger', () => {
    expect(remainingTone(100)).toBe('ok');
    expect(remainingTone(50)).toBe('ok');
    expect(remainingTone(49.9)).toBe('warn');
    expect(remainingTone(20)).toBe('warn');
    expect(remainingTone(19.9)).toBe('danger');
    expect(remainingTone(0)).toBe('danger');
  });
});
