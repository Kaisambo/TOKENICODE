import { useCallback, useState } from 'react';
import { type ChatMessage, useChatStore } from '../../stores/chatStore';
import { bridge } from '../../lib/tauri-bridge';
import { useT } from '../../lib/i18n';

interface Props {
  message: ChatMessage;
  /** When true, card renders in floating overlay mode (no left margin). */
  floating?: boolean;
}

interface SchemaProperty {
  type?: string | string[];
  title?: string;
  description?: string;
  enum?: unknown[];
  default?: unknown;
  format?: string;
}

type Schema = {
  properties?: Record<string, SchemaProperty>;
  required?: string[];
};

/**
 * ElicitationCard — Claude Desktop-style MCP elicitation form.
 *
 * The CLI's stream-json control protocol sends `control_request/elicitation`
 * with a JSON-Schema form; we render its fields and return
 * `{ action, content }` via `respond_elicitation`.
 */
export function ElicitationCard({ message, floating }: Props) {
  const t = useT();
  const data = message.elicitationData;
  const schema = (data?.requestedSchema ?? {}) as Schema;
  const properties = schema.properties ?? {};

  const [values, setValues] = useState<Record<string, unknown>>(() => {
    const init: Record<string, unknown> = {};
    for (const [key, prop] of Object.entries(properties)) {
      if (prop?.default !== undefined) init[key] = prop.default;
      else if (prop?.type === 'boolean') init[key] = false;
    }
    return init;
  });
  const [error, setError] = useState<string | null>(null);

  const interactionState = message.interactionState ?? (message.resolved ? 'resolved' : 'pending');
  const isPending = interactionState === 'pending';
  const isSending = interactionState === 'sending';
  const isResolved = interactionState === 'resolved';
  const isFailed = interactionState === 'failed';

  const resolveOwner = useCallback((): { tabId: string; stdinId: string } | null => {
    if (message.owner?.tabId && message.owner.stdinId) return { ...message.owner };
    const tabs = Array.from(useChatStore.getState().tabs.values());
    const match = tabs.find((tab) => tab.messages.some((m) => m.id === message.id));
    const stdinId = match?.sessionMeta.stdinId;
    if (match && stdinId) return { tabId: match.tabId, stdinId };
    return null;
  }, [message.id, message.owner]);

  const order = data?.propertyOrder?.length ? data.propertyOrder : Object.keys(properties);
  const required = new Set(schema.required ?? []);

  const setValue = (key: string, value: unknown) => {
    setValues((prev) => ({ ...prev, [key]: value }));
    setError(null);
  };

  const respond = async (action: 'accept' | 'decline' | 'cancel') => {
    if (!data?.requestId) return;
    if (action === 'accept') {
      for (const key of required) {
        const value = values[key];
        const empty = value === undefined || value === null
          || (typeof value === 'string' && value.trim() === '');
        if (empty) {
          setError(`${t('msg.elicitationRequired')}: ${properties[key]?.title ?? key}`);
          return;
        }
      }
    }
    const owner = resolveOwner();
    if (!owner) return;
    const store = useChatStore.getState();
    store.setInteractionState(owner.tabId, message.id, 'sending');
    try {
      await bridge.respondElicitation(
        owner.stdinId,
        data.requestId,
        action,
        action === 'accept' ? values : undefined,
      );
      store.setInteractionState(owner.tabId, message.id, 'resolved');
      store.setSessionStatus(owner.tabId, 'running');
      store.setActivityStatus(owner.tabId, { phase: 'thinking' });
    } catch (err) {
      store.setInteractionState(owner.tabId, message.id, 'failed', String(err));
    }
  };

  const renderField = (key: string) => {
    const prop = properties[key] ?? {};
    const label = prop.title ?? key;
    const value = values[key];
    const common = 'w-full rounded-lg border border-border-subtle bg-bg-secondary/50 '
      + 'px-2.5 py-1.5 text-xs text-text-primary focus:outline-none focus:border-accent';

    if (Array.isArray(prop.enum)) {
      return (
        <select
          className={common}
          value={value === undefined ? '' : String(value)}
          onChange={(e) => setValue(key, e.target.value)}
        >
          <option value="">—</option>
          {prop.enum.map((option, index) => (
            <option key={index} value={String(option)}>{String(option)}</option>
          ))}
        </select>
      );
    }
    if (prop.type === 'boolean') {
      return (
        <label className="flex items-center gap-2 text-xs text-text-primary cursor-pointer">
          <input
            type="checkbox"
            checked={!!value}
            onChange={(e) => setValue(key, e.target.checked)}
          />
          {label}
        </label>
      );
    }
    if (prop.type === 'number' || prop.type === 'integer') {
      return (
        <input
          type="number"
          className={common}
          value={value === undefined ? '' : String(value)}
          onChange={(e) => setValue(key, e.target.value === '' ? undefined : Number(e.target.value))}
        />
      );
    }
    const multiline = prop.format === 'textarea' || (prop.description?.length ?? 0) > 120;
    return multiline ? (
      <textarea
        className={`${common} min-h-[64px] resize-y`}
        value={String(value ?? '')}
        onChange={(e) => setValue(key, e.target.value)}
      />
    ) : (
      <input
        type="text"
        className={common}
        value={String(value ?? '')}
        onChange={(e) => setValue(key, e.target.value)}
      />
    );
  };

  if (!data) return null;

  return (
    <div
      className={`${floating ? '' : 'ml-11'} animate-scale-in ${isResolved ? 'opacity-60' : ''}`}
      {...(import.meta.env.DEV && { 'data-testid': 'elicitation-card' })}
    >
      <div className={`rounded-xl border overflow-hidden transition-all duration-200
        ${isResolved
          ? 'border-border-subtle bg-bg-secondary/30'
          : isFailed
            ? 'border-l-[3px] border-l-error border-error/20 bg-error/5'
            : 'border-l-[3px] border-l-accent border-r border-t border-b border-r-accent/20 border-t-accent/20 border-b-accent/20 bg-gradient-to-r from-accent/5 to-transparent shadow-sm'
        }`}>
        <div className="flex items-start gap-2.5 px-3 py-2.5">
          <svg width="14" height="14" viewBox="0 0 14 14" fill="none"
            stroke="currentColor" strokeWidth="1.5"
            className="text-accent flex-shrink-0 mt-0.5">
            <path d="M2 3.5h10M2 7h10M2 10.5h6" />
          </svg>
          <div className="flex-1 min-w-0">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-xs font-semibold text-text-primary">
                {t('msg.elicitationTitle')}
              </span>
              {data.mcpServerName && (
                <code className="text-[10px] px-1.5 py-0.5 rounded
                  bg-accent/10 text-accent font-mono font-medium">
                  {data.mcpServerName}
                </code>
              )}
            </div>
            {data.message && (
              <p className="text-[11px] text-text-muted mt-1 leading-relaxed">
                {data.message}
              </p>
            )}
          </div>
          {isResolved && (
            <span className="flex items-center gap-1 flex-shrink-0">
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none"
                stroke="currentColor" strokeWidth="1.5" className="text-success">
                <path d="M2.5 6l2.5 2.5 4.5-4.5" />
              </svg>
              <span className="text-[11px] text-success font-medium">{t('msg.responded')}</span>
            </span>
          )}
          {isSending && (
            <span className="flex items-center gap-1 flex-shrink-0">
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none"
                className="text-text-muted animate-spin">
                <circle cx="6" cy="6" r="4.5" stroke="currentColor" strokeWidth="1.5"
                  strokeDasharray="14 14" />
              </svg>
              <span className="text-[11px] text-text-muted">Sending...</span>
            </span>
          )}
        </div>

        {isPending && order.length > 0 && (
          <div className="px-3 pb-2 space-y-2">
            {order.map((key) => (
              <div key={key}>
                {properties[key]?.type !== 'boolean' && (
                  <label className="block text-[11px] text-text-muted mb-1">
                    {properties[key]?.title ?? key}
                    {required.has(key) ? ' *' : ''}
                  </label>
                )}
                {renderField(key)}
                {properties[key]?.description && (
                  <p className="text-[10px] text-text-muted mt-1">
                    {properties[key].description}
                  </p>
                )}
              </div>
            ))}
          </div>
        )}

        {error && (
          <div className="px-3 pb-2 text-[11px] text-error">{error}</div>
        )}
        {isFailed && (
          <div className="px-3 pb-2 text-[11px] text-error">
            {message.interactionError || 'Failed to send response'}
          </div>
        )}

        {isPending && (
          <div className="flex items-center gap-2 px-3 py-2.5 border-t border-border-subtle/50
            bg-bg-secondary/20">
            <button
              onClick={() => respond('accept')}
              className="px-4 py-2 rounded-lg text-xs font-semibold
                border-2 border-success/40 text-success bg-success/5
                hover:bg-success/15 transition-smooth cursor-pointer"
            >
              {t('msg.elicitationAccept')}
            </button>
            <button
              onClick={() => respond('decline')}
              className="px-3 py-2 rounded-lg text-xs font-medium
                text-text-muted border border-border-subtle
                hover:bg-bg-secondary hover:text-text-primary transition-smooth cursor-pointer"
            >
              {t('msg.elicitationDecline')}
            </button>
            <button
              onClick={() => respond('cancel')}
              className="px-3 py-2 rounded-lg text-xs font-medium text-text-muted
                hover:text-text-primary transition-smooth cursor-pointer"
            >
              {t('msg.elicitationCancel')}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
