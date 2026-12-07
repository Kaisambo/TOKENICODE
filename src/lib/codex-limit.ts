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
  /** Epoch ms when this snapshot was received (stamped by the store). */
  receivedAtMs?: number | null;
}

export interface ResetRemaining {
  hours: number;
  minutes: number;
}

/** Remaining time until the primary window resets. `now` is epoch milliseconds,
 *  `primaryResetAt` epoch seconds, `primaryResetAfterSeconds` a relative fallback.
 *  Returns `null` when no reset info exists, `{0,0}` when it already elapsed. */
export function resetRemainingParts(limit: LimitInfo, now: number): ResetRemaining | null {
  const anchorMs = limit.receivedAtMs ?? now;
  const resetAt =
    limit.primaryResetAt ??
    (limit.primaryResetAfterSeconds != null ? anchorMs / 1000 + limit.primaryResetAfterSeconds : null);
  if (resetAt == null) return null;
  const totalSeconds = resetAt - now / 1000;
  if (totalSeconds <= 0) return { hours: 0, minutes: 0 };
  return {
    hours: Math.floor(totalSeconds / 3600),
    minutes: Math.floor((totalSeconds % 3600) / 60),
  };
}

export type LimitTone = 'ok' | 'warn' | 'danger';

/** Remaining share of the primary window, clamped; null without a used percent. */
export function remainingPercent(limit: LimitInfo): number | null {
  const used = limit.primaryUsedPercent;
  if (used == null) return null;
  return Math.min(100, Math.max(0, 100 - used));
}

/** Threshold coloring by remaining: >=50 ok, 20-49 warn, <20 danger. */
export function remainingTone(remaining: number): LimitTone {
  if (remaining >= 50) return 'ok';
  if (remaining >= 20) return 'warn';
  return 'danger';
}
