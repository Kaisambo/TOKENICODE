import { useCallback, useEffect, useState } from 'react';
import { bridge } from '../../lib/tauri-bridge';
import type { PluginInfo } from '../../lib/tauri-bridge';
import { useT } from '../../lib/i18n';

export function PluginsTab() {
  const t = useT();
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [pending, setPending] = useState<string | null>(null);

  const fetchPlugins = useCallback(async () => {
    setIsLoading(true);
    try {
      const list = await bridge.listPlugins();
      setPlugins(list);
    } catch (e) {
      console.error('[plugins] list failed', e);
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    fetchPlugins();
  }, [fetchPlugins]);

  const handleToggle = useCallback(async (plugin: PluginInfo) => {
    setPending(plugin.key);
    try {
      const next = !plugin.enabled;
      await bridge.setPluginEnabled(plugin.key, next);
      setPlugins((prev) => prev.map((p) => (p.key === plugin.key ? { ...p, enabled: next } : p)));
    } catch (e) {
      console.error('[plugins] toggle failed', e);
    } finally {
      setPending(null);
    }
  }, []);

  const enabledCount = plugins.filter((p) => p.enabled).length;

  return (
    <div className="space-y-4">
      {/* Header row */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <h3 className="text-[13px] font-medium text-text-primary">
            {t('plugins.title')}
          </h3>
          <span className="text-xs text-text-tertiary">
            {t('plugins.enabledCount')
              .replace('{enabled}', String(enabledCount))
              .replace('{total}', String(plugins.length))}
          </span>
        </div>
        <button
          onClick={() => fetchPlugins()}
          className="p-1.5 rounded hover:bg-bg-secondary
            text-text-tertiary transition-smooth"
          title={t('plugins.refresh')}
        >
          <svg width="14" height="14" viewBox="0 0 12 12" fill="none"
            stroke="currentColor" strokeWidth="1.5">
            <path d="M1 6a5 5 0 019-2M11 6a5 5 0 01-9 2" />
            <path d="M10 1v3h-3M2 11V8h3" />
          </svg>
        </button>
      </div>

      <p className="text-xs text-text-tertiary">
        {t('plugins.hint')}
      </p>

      <div className="space-y-2">
        {isLoading ? (
          <div className="flex items-center justify-center py-6">
            <div className="w-5 h-5 border-2 border-accent/30
              border-t-accent rounded-full animate-spin" />
          </div>
        ) : plugins.length === 0 ? (
          <p className="text-[13px] text-text-tertiary text-center py-6">
            {t('plugins.empty')}
          </p>
        ) : (
          plugins.map((plugin) => (
            <PluginCard
              key={plugin.key}
              plugin={plugin}
              pending={pending === plugin.key}
              onToggle={() => handleToggle(plugin)}
              t={t}
            />
          ))
        )}
      </div>
    </div>
  );
}

function PluginCard({
  plugin,
  pending,
  onToggle,
  t,
}: {
  plugin: PluginInfo;
  pending: boolean;
  onToggle: () => void;
  t: (key: string) => string;
}) {
  const badges: string[] = [];
  if (plugin.skills > 0) badges.push(`${plugin.skills} ${t('plugins.skills')}`);
  if (plugin.commands > 0) badges.push(`${plugin.commands} ${t('plugins.commands')}`);
  if (plugin.agents > 0) badges.push(`${plugin.agents} ${t('plugins.agents')}`);
  if (plugin.has_hooks) badges.push(t('plugins.hooks'));
  if (plugin.has_mcp) badges.push('MCP');

  return (
    <div className={`px-4 py-3 rounded-lg transition-smooth border
      ${plugin.enabled ? 'border-border-subtle' : 'border-border-subtle opacity-60'}`}>
      <div className="flex items-start gap-2">
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none"
          stroke="currentColor" strokeWidth="1.5"
          className="text-text-tertiary flex-shrink-0 mt-1">
          <path d="M6 2v4H2v4h4v4h4v-4h4V6h-4V2H6z" />
        </svg>
        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-[13px] font-medium text-text-primary truncate">
              {plugin.name}
            </span>
            {plugin.version && (
              <span className="px-2 py-0.5 text-[10px] rounded-md
                bg-blue-500/15 text-blue-400 font-medium flex-shrink-0">
                v{plugin.version}
              </span>
            )}
            <span className="px-2 py-0.5 text-[10px] rounded-md
              bg-bg-tertiary text-text-tertiary font-medium flex-shrink-0">
              {plugin.marketplace}
            </span>
          </div>
          {plugin.description && (
            <p className="text-xs text-text-muted mt-1 line-clamp-2">
              {plugin.description}
            </p>
          )}
          <div className="flex items-center gap-1.5 flex-wrap mt-1.5">
            {badges.map((b) => (
              <span key={b} className="px-1.5 py-0.5 text-[10px] rounded
                bg-bg-secondary text-text-tertiary">
                {b}
              </span>
            ))}
            {plugin.author && (
              <span className="text-[10px] text-text-tertiary ml-auto truncate">
                {plugin.author}
              </span>
            )}
          </div>
        </div>

        {/* Toggle switch */}
        <button
          onClick={onToggle}
          disabled={pending}
          role="switch"
          aria-checked={plugin.enabled}
          title={plugin.enabled ? t('plugins.disable') : t('plugins.enable')}
          className={`flex-shrink-0 relative w-9 h-5 rounded-full transition-smooth mt-0.5
            ${plugin.enabled ? 'bg-accent' : 'bg-bg-tertiary'}
            ${pending ? 'opacity-50' : 'hover:opacity-90'}`}
        >
          <span
            className={`absolute top-0.5 w-4 h-4 rounded-full bg-white shadow transition-smooth
              ${plugin.enabled ? 'left-[18px]' : 'left-0.5'}`}
          />
        </button>
      </div>
    </div>
  );
}
