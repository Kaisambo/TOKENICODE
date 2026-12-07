import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';

type Status = { pending: boolean; loggedIn: boolean; error?: string };
export function CodexLogin({ onClose, onDelete }: { onClose: () => void; onDelete: () => void }) {
  const [status, setStatus] = useState<Status>();
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const s = await invoke<Status>('codex_auth_status');
        if (!live) return;
        setStatus(s);
        if (s.pending) timer = setTimeout(poll, 1800);
      } catch { if (live) setError('Unable to check sign-in status.'); }
    }
    void poll();
    return () => { live = false; clearTimeout(timer); };
  }, [code, busy]);
  async function login() {
    setBusy(true); setError('');
    try {
      const device = await invoke<{ userCode: string }>('codex_start_login');
      setCode(device.userCode);
      setStatus({ pending: true, loggedIn: false });
      await openUrl('https://auth.openai.com/codex/device');
    } catch { setError('Unable to open device sign-in.'); }
    finally { setBusy(false); }
  }
  return <section className="space-y-2 p-4 text-sm">
    <p role="status">{status?.pending ? 'Waiting for device authorization' : status?.loggedIn ? 'Signed in to Codex' : 'Sign in with your ChatGPT account'}</p>
    {status?.pending && code && <p>Device code: <strong>{code}</strong></p>}
    {(error || status?.error) && <p role="alert">{error || status?.error}</p>}
    <div className="flex gap-3"><button disabled={busy} onClick={login}>Open device sign-in</button><button onClick={onClose}>Close</button><button onClick={onDelete}>Remove profile</button></div>
  </section>;
}
