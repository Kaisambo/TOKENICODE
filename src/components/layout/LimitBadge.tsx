import { useEffect, useState } from 'react';
import { useLimitStore, initLimitTracking } from '../../stores/limitStore';
import {
  remainingPercent,
  remainingTone,
  resetRemainingParts,
  type LimitInfo,
  type LimitTone,
} from '../../lib/codex-limit';
import { useT } from '../../lib/i18n';

const TONE_CLASS: Record<LimitTone, string> = {
  ok: 'text-green-500',
  warn: 'text-amber-500',
  danger: 'text-red-500',
};

const R = 6;
const CIRCUMFERENCE = 2 * Math.PI * R;

/** Store-connected wrapper: keeps the snapshot live and ticks the reset countdown. */
export function LimitBadge() {
  const limit = useLimitStore((s) => s.limit);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    initLimitTracking();
  }, []);

  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(id);
  }, []);

  return <LimitBadgeView limit={limit} now={now} />;
}

/** Presentational ring: no store access, so it renders deterministically. */
export function LimitBadgeView({ limit, now }: { limit: LimitInfo | null; now: number }) {
  const t = useT();

  if (!limit) return null;
  const remaining = remainingPercent(limit);
  if (remaining == null) return null;

  const tone = remainingTone(remaining);
  const reset = resetRemainingParts(limit, now);

  const parts = [`${t('limit.remaining')} ${Math.round(remaining)}%`];
  if (reset && (reset.hours > 0 || reset.minutes > 0)) {
    const dur = reset.hours > 0
      ? `${reset.hours} ${t('limit.hours')} ${reset.minutes} ${t('limit.minutes')}`
      : `${reset.minutes} ${t('limit.minutes')}`;
    parts.push(`${t('limit.resetsIn')} ${dur}`);
  }
  if (limit.planType) parts.push(limit.planType);
  const label = parts.join(' · ');

  const filled = (remaining / 100) * CIRCUMFERENCE;

  return (
    <div
      className={`w-full flex items-center px-3 py-1 text-[11px] ${TONE_CLASS[tone]}`}
      title={label}
      data-testid="codex-limit-badge"
    >
      <svg width="14" height="14" viewBox="0 0 14 14" role="img" aria-label={label}>
        <circle cx="7" cy="7" r={R} fill="none" stroke="currentColor" strokeWidth="2" opacity={0.2} />
        {remaining > 0 && (
          <circle
            cx="7"
            cy="7"
            r={R}
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeDasharray={`${filled} ${CIRCUMFERENCE - filled}`}
            strokeLinecap="round"
            transform="rotate(-90 7 7)"
          />
        )}
      </svg>
    </div>
  );
}
