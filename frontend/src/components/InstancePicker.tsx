import { useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { isMobileOs } from '../platform/platform';

/** Écran affiché au premier lancement Tauri (aucune instance configurée). */
export function InstancePicker({ initialUrl, onCancel }: { initialUrl?: string; onCancel?: () => void } = {}) {
  const { t } = useTranslation('desktop');
  const [url, setUrl] = useState(initialUrl ?? 'https://');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke('instance_url_set', { url });
      window.location.reload();
    } catch {
      setError(t('instancePicker.invalid'));
      setBusy(false);
    }
  }

  return (
    <div className="min-h-[calc(100*var(--app-vh)-var(--titlebar-inset))] flex items-center justify-center bg-surface-base text-txt-primary px-4"
      style={{ paddingTop: 'max(1rem, var(--safe-top))', paddingBottom: 'max(1rem, var(--safe-bottom))' }}>
      <form onSubmit={submit} className="w-full max-w-md rounded-lg bg-surface-elevated p-8 space-y-4">
        <h1 className="text-2xl font-bold text-center">{t('instancePicker.title')}</h1>
        <label className="block text-xs font-semibold uppercase text-txt-secondary" htmlFor="instance-url">{t('instancePicker.hint')}</label>
        <input
          id="instance-url"
          autoFocus={!isMobileOs()}
          autoCapitalize="none"
          autoCorrect="off"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          className="w-full rounded bg-surface-input px-3 py-2.5 outline-none focus:ring-2 focus:ring-accent-primary"
          inputMode="url"
          spellCheck={false}
        />
        {/^http:\/\//i.test(url.trim()) && <p role="status" className="text-sm text-txt-warning">{t('instancePicker.insecure')}</p>}
        {error && <p role="alert" className="text-sm text-red-300">{error}</p>}
        <button disabled={busy} className="w-full rounded bg-accent-primary py-2.5 font-medium text-white disabled:opacity-50">{t('instancePicker.continue')}</button>
        {onCancel && (
          <button type="button" onClick={onCancel} disabled={busy} className="w-full rounded bg-surface-input py-2.5 font-medium text-txt-secondary disabled:opacity-50">{t('instancePicker.cancel')}</button>
        )}
      </form>
    </div>
  );
}
