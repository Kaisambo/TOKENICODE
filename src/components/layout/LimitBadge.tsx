import { useEffect, useState } from 'react';
import { useLimitStore, initLimitTracking } from '../../stores/limitStore';
import { limitTone, resetRemainingParts, type LimitTone } from '../../lib/codex-limit';
import { useT } from '../../lib/i18n';

const TONE_CLASS: Record<LimitTone, string> = {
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
  if (remaining && (remaining.hours > 0 || remaining.minutes > 0)) {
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
