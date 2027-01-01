import React, { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { api } from '../../api/client';
import {
  AccountPanel,
  AppearancePanel,
  VoicePanel,
  NotificationsPanel,
  ConnectionsPanel,
  PrivacyPanel,
  KeybindsPanel,
  DesktopPanel,
  DesktopDownloadPanel,
  SettingsPanelSuspense,
} from '../modals/lazySettingsPanels';
import { MobileScreenHeader } from './MobileScreenHeader';
import { TransferIndicator } from './TransferIndicator';
import { isElectron, isMobileApp } from '../../platform/platform';

/**
 * One settings panel as a pushed screen (`settings-<panel>`). The list of
 * panels lives on the You screen, so there is a single place to find them.
 */
interface MobileSettingsScreenProps {
  initialPanel: string;
}

type PanelTitleKey =
  | 'settings:nav.tabs.account'
  | 'settings:nav.tabs.appearance'
  | 'settings:nav.tabs.voice'
  | 'settings:nav.tabs.notifications'
  | 'settings:nav.tabs.privacy'
  | 'settings:nav.tabs.connections'
  | 'settings:nav.tabs.keybinds'
  | 'settings:nav.tabs.desktop'
  | 'mobile:you.app';

/** Inside the phone app, the Desktop panel holds the app's own settings: it is titled "App". */
export function desktopTitleKey(): PanelTitleKey {
  return isMobileApp() ? 'mobile:you.app' : 'settings:nav.tabs.desktop';
}

/**
 * Every panel this screen can open directly: its header title and its body. The
 * body is a function so Desktop can decide at render time, the one entry that
 * depends on where the client runs. Inside the app it is the app's own
 * settings, in a browser it is the download offer, which is the same wiring the
 * settings modal uses. `instanceVersion` is null until the instance info
 * request lands, and stays null if it failed.
 */
const panelConfig: Record<
  string,
  { titleKey: PanelTitleKey; body: (instanceVersion: string | null) => React.ReactNode }
> = {
  account: { titleKey: 'settings:nav.tabs.account', body: () => <AccountPanel /> },
  appearance: { titleKey: 'settings:nav.tabs.appearance', body: () => <AppearancePanel /> },
  voice: { titleKey: 'settings:nav.tabs.voice', body: () => <VoicePanel /> },
  notifications: { titleKey: 'settings:nav.tabs.notifications', body: () => <NotificationsPanel /> },
  privacy: { titleKey: 'settings:nav.tabs.privacy', body: () => <PrivacyPanel /> },
  connections: { titleKey: 'settings:nav.tabs.connections', body: () => <ConnectionsPanel /> },
  keybinds: { titleKey: 'settings:nav.tabs.keybinds', body: () => <KeybindsPanel /> },
  desktop: {
    titleKey: 'settings:nav.tabs.desktop',
    body: (instanceVersion) =>
      isElectron() ? <DesktopPanel /> : <DesktopDownloadPanel version={instanceVersion} />,
  },
};

export function MobileSettingsScreen({ initialPanel }: MobileSettingsScreenProps) {
  const { t } = useTranslation(['mobile', 'settings', 'common']);

  // The browser's Desktop panel builds its download links from the instance
  // version, the same source the settings modal reads them from. Nothing else
  // on this screen needs it, so no other panel starts the request.
  const needsInstanceVersion = initialPanel === 'desktop' && !isElectron();
  const [instanceVersion, setInstanceVersion] = useState<string | null>(null);

  useEffect(() => {
    if (!needsInstanceVersion) return;
    let cancelled = false;
    api.instance.info()
      .then((info) => { if (!cancelled) setInstanceVersion(info.version); })
      .catch(() => { /* Non-critical: without a version every link falls back to the releases listing. */ });
    return () => { cancelled = true; };
  }, [needsInstanceVersion]);

  const panel = panelConfig[initialPanel];
  if (!panel) return null;
  const titleKey = initialPanel === 'desktop' ? desktopTitleKey() : panel.titleKey;

  return (
    <div className="flex flex-col h-full bg-surface-base">
      <MobileScreenHeader title={t(titleKey)} rightActions={<TransferIndicator />} />
      <div className="flex-1 overflow-y-auto p-4">
        <SettingsPanelSuspense key={initialPanel}>{panel.body(instanceVersion)}</SettingsPanelSuspense>
      </div>
    </div>
  );
}
