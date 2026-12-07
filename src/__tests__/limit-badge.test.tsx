import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { LimitBadgeView } from '../components/layout/LimitBadge';

const NOW = 1_000_000;

function render(limit: Parameters<typeof LimitBadgeView>[0]['limit']): string {
  return renderToStaticMarkup(<LimitBadgeView limit={limit} now={NOW} />);
}

function dashFirst(html: string): number {
  const match = html.match(/stroke-dasharray="([^"]+)"/);
  return match ? Number.parseFloat(match[1]) : Number.NaN;
}

describe('LimitBadgeView', () => {
  it('renders nothing without limit data', () => {
    expect(render(null)).toBe('');
    expect(render({})).toBe('');
  });

  it('renders a ring filled by the remaining share and a remaining tooltip', () => {
    const html = render({
      primaryUsedPercent: 56,
      planType: 'prolite',
      primaryResetAfterSeconds: 7800,
      receivedAtMs: NOW,
    });

    expect(html).toContain('data-testid="codex-limit-badge"');
    expect(html).toContain('Осталось 44%');
    expect(html).toContain('сброс через 2 ч 10 м');
    expect(html).toContain('prolite');
    expect(html).not.toContain('56%');
    expect(html).toContain('text-amber-500');
    expect(dashFirst(html)).toBeCloseTo((44 / 100) * 2 * Math.PI * 6, 1);
  });

  it('clamps a fully used window to an empty red ring', () => {
    const html = render({ primaryUsedPercent: 100 });

    expect(html).toContain('Осталось 0%');
    expect(html).toContain('text-red-500');
    expect((html.match(/<circle/g) ?? []).length).toBe(1);
    expect(html).not.toContain('stroke-dasharray');
  });

  it('omits the reset part when no reset info exists', () => {
    const html = render({ primaryUsedPercent: 0 });

    expect(html).toContain('Осталось 100%');
    expect(html).not.toContain('сброс через');
    expect(html).toContain('text-green-500');
  });
});
