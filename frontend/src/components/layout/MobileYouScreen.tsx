import React, { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useUIStore } from '../../stores/uiStore';
import { useAuthStore } from '../../stores/authStore';
import { Avatar } from '../ui/Avatar';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { parseFederatedUsername } from '../../utils/identity';
import { replaceEmojiShortcodes, useEmojiShortcodeNames } from '../../utils/emojiShortcodes';
import { useInstanceUpdateBadge } from '../../hooks/useInstanceUpdateBadge';
import { useHubUpdateState } from '../../hooks/useHubUpdateState';
import { PeerVoxMark } from '../projectHub/PeerVoxMark';
import { HubUpdateDot } from '../projectHub/HubUpdateDot';
import { isElectron, isMobileOs } from '../../platform/platform';
import { desktopTitleKey } from './MobileSettingsScreen';

/**
 * A row on the You screen. `badge` is drawn at the trailing edge, before the
 * chevron; a badge must name itself (the PeerVox row passes `HubUpdateDot`,
 * which carries its own label).
 */
interface ActionRow {
  label: string;
  icon: React.ReactNode;
  action: () => void;
  badge?: React.ReactNode;
}

/** Icons of the settings rows, one per panel. */
const ICONS: Record<string, React.ReactNode> = {
  account: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M15.75 6a3.75 3.75 0 11-7.5 0 3.75 3.75 0 017.5 0zM4.501 20.118a7.5 7.5 0 0114.998 0A17.933 17.933 0 0112 21.75c-2.676 0-5.216-.584-7.499-1.632z" />
    </svg>
  ),
  appearance: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M4.098 19.902a3.75 3.75 0 005.304 0l6.401-6.402M6.75 21A3.75 3.75 0 013 17.25V4.125C3 3.504 3.504 3 4.125 3h5.25c.621 0 1.125.504 1.125 1.125v4.072M6.75 21a3.75 3.75 0 003.75-3.75V8.197M6.75 21h13.125c.621 0 1.125-.504 1.125-1.125v-5.25c0-.621-.504-1.125-1.125-1.125h-4.072M10.5 8.197l2.88-2.88c.438-.439 1.15-.439 1.59 0l3.712 3.713c.44.439.44 1.151 0 1.59l-2.879 2.879M6.75 17.25h.008v.008H6.75v-.008z" />
    </svg>
  ),
  voice: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M12 18.75a6 6 0 006-6v-1.5m-6 7.5a6 6 0 01-6-6v-1.5m6 7.5v3.75m-3.75 0h7.5M12 15.75a3 3 0 01-3-3V4.5a3 3 0 116 0v8.25a3 3 0 01-3 3z" />
    </svg>
  ),
  notifications: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M14.857 17.082a23.848 23.848 0 005.454-1.31A8.967 8.967 0 0118 9.75V9A6 6 0 006 9v.75a8.967 8.967 0 01-2.312 6.022c1.733.64 3.56 1.085 5.455 1.31m5.714 0a24.255 24.255 0 01-5.714 0m5.714 0a3 3 0 11-5.714 0" />
    </svg>
  ),
  privacy: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285z" />
    </svg>
  ),
  connections: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M13.19 8.688a4.5 4.5 0 011.242 7.244l-4.5 4.5a4.5 4.5 0 01-6.364-6.364l1.757-1.757m9.86-4.122a4.5 4.5 0 00-6.364-6.364L4.5 6.325a4.5 4.5 0 001.242 7.244" />
    </svg>
  ),
  instance: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M5.25 14.25h13.5m-13.5 0a3 3 0 01-3-3m3 3a3 3 0 100 6h13.5a3 3 0 100-6m-16.5-3a3 3 0 013-3h13.5a3 3 0 013 3m-19.5 0a4.5 4.5 0 01.9-2.7L5.737 5.1a3.375 3.375 0 012.7-1.35h7.126c1.062 0 2.062.5 2.7 1.35l2.587 3.45a4.5 4.5 0 01.9 2.7m0 0a3 3 0 01-3 3m0 3h.008v.008h-.008v-.008zm0-6h.008v.008h-.008v-.008zm-3 6h.008v.008h-.008v-.008zm0-6h.008v.008h-.008v-.008z" />
    </svg>
  ),
  keybinds: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M2.25 7.125C2.25 6.504 2.754 6 3.375 6h6c.621 0 1.125.504 1.125 1.125v3.75c0 .621-.504 1.125-1.125 1.125h-6a1.125 1.125 0 01-1.125-1.125v-3.75zM14.25 8.625c0-.621.504-1.125 1.125-1.125h5.25c.621 0 1.125.504 1.125 1.125v8.25c0 .621-.504 1.125-1.125 1.125h-5.25a1.125 1.125 0 01-1.125-1.125v-8.25zM3.75 16.125c0-.621.504-1.125 1.125-1.125h5.25c.621 0 1.125.504 1.125 1.125v2.25c0 .621-.504 1.125-1.125 1.125h-5.25a1.125 1.125 0 01-1.125-1.125v-2.25z" />
    </svg>
  ),
  desktop: (
    <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
      <path strokeLinecap="round" strokeLinejoin="round" d="M9 17.25v1.007a3 3 0 01-.879 2.122L7.5 21h9l-.621-.621A3 3 0 0115 18.257V17.25m6-12V15a2.25 2.25 0 01-2.25 2.25H5.25A2.25 2.25 0 013 15V5.25m18 0A2.25 2.25 0 0018.75 3H5.25A2.25 2.25 0 003 5.25m18 0V12a9 9 0 01-9 9m0 0a9 9 0 01-9-9" />
    </svg>
  ),
};

export function MobileYouScreen() {
  useEmojiShortcodeNames();
  const { t } = useTranslation(['mobile', 'settings', 'common', 'admin', 'project']);
  const pushMobileScreen = useUIStore((s) => s.pushMobileScreen);
  const user = useAuthStore((s) => s.user);
  const logout = useAuthStore((s) => s.logout);
  const [showLogoutConfirm, setShowLogoutConfirm] = useState(false);
  const updateBadge = useInstanceUpdateBadge();
  const hubUpdate = useHubUpdateState();

  if (!user) return null;

  const avatarUrl = user.avatar ? `/api/uploads/${user.avatar}` : null;
  const bannerUrl = user.banner ? `/api/uploads/${user.banner}` : null;

  const row = (id: string, label: string, icon: React.ReactNode, badge?: React.ReactNode): ActionRow => ({
    label,
    icon,
    action: () => pushMobileScreen(`settings-${id}`),
    badge,
  });

  // The single list of settings on a phone: the You screen is where the user
  // looks for them. Keybinds needs a physical keyboard and the desktop app's
  // global shortcuts, so phones never list it (the phone app also exposes
  // `window.peervox`, hence the OS check). Desktop is listed everywhere: in the
  // app it holds the app's own settings (updates, instance), in a browser it
  // is the download offer.
  const groups: { heading: string | null; rows: ActionRow[] }[] = [
    {
      heading: t('settings:nav.userSettings'),
      rows: [
        row('account', t('mobile:you.editProfile'), ICONS.account),
        {
          label: t('common:labels.friends'),
          icon: (
        <svg className="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
          <path strokeLinecap="round" strokeLinejoin="round" d="M15 19.128a9.38 9.38 0 002.625.372 9.337 9.337 0 004.121-.952 4.125 4.125 0 00-7.533-2.493M15 19.128v-.003c0-1.113-.285-2.16-.786-3.07M15 19.128v.106A12.318 12.318 0 018.624 21c-2.331 0-4.512-.645-6.374-1.766l-.001-.109a6.375 6.375 0 0111.964-3.07M12 6.375a3.375 3.375 0 11-6.75 0 3.375 3.375 0 016.75 0zm8.25 2.25a2.625 2.625 0 11-5.25 0 2.625 2.625 0 015.25 0z" />
        </svg>
          ),
          action: () => pushMobileScreen('friends'),
        },
        row('privacy', t('settings:nav.tabs.privacy'), ICONS.privacy),
        row('connections', t('settings:nav.tabs.connections'), ICONS.connections),
      ],
    },
    {
      heading: t('settings:nav.appSettings'),
      rows: [
        row('appearance', t('settings:nav.tabs.appearance'), ICONS.appearance),
        row('voice', t('settings:nav.tabs.voice'), ICONS.voice),
        row('notifications', t('settings:nav.tabs.notifications'), ICONS.notifications),
        ...(isElectron() && !isMobileOs() ? [row('keybinds', t('settings:nav.tabs.keybinds'), ICONS.keybinds)] : []),
        row('desktop', t(desktopTitleKey()), ICONS.desktop),
      ],
    },
    ...(user.isAdmin
      ? [{
          heading: t('settings:nav.administration'),
          rows: [row('instance', t('settings:nav.tabs.instance'), ICONS.instance, updateBadge
            ? <span className="w-1.5 h-1.5 rounded-full bg-accent-amber" role="img" aria-label={t('admin:updates.badge.settingsAriaLabel')} />
            : null)],
        }]
      : []),
    {
      heading: null,
      rows: [{
        label: t('project:nav.label'),
        icon: <PeerVoxMark size={20} className="w-5 h-5" />,
        action: () => pushMobileScreen('peervox'),
        badge: hubUpdate.state === 'updated' ? <HubUpdateDot /> : null,
      }],
    },
  ];

  return (
    <div className="flex flex-col h-full bg-surface-base overflow-y-auto">
      {/* Profile card */}
      <div className="mx-4 mt-4 rounded-xl overflow-hidden bg-surface-channel">
        {/* Banner or accent background */}
        <div
          className="h-24 relative"
          style={{
            background: bannerUrl
              ? `url(/api/uploads/${user.banner}) center/cover`
              : user.accentColor || 'linear-gradient(135deg, rgb(var(--accent-primary)), rgb(var(--accent-lavender)))',
          }}
        />

        {/* Avatar overlay */}
        <div className="px-4 -mt-10 relative z-10">
          <div className="w-20 h-20 rounded-full border-4 border-surface-channel overflow-hidden">
            <Avatar
              src={avatarUrl}
              name={user.displayName ?? user.username}
              avatarColor={user.avatarColor}
              size={72}
            />
          </div>
        </div>

        {/* User info */}
        <div className="px-4 pb-4 pt-2">
          <h2 className="text-lg font-bold text-txt-primary">
            {user.displayName ?? user.username}
          </h2>
          <p className="text-sm text-txt-secondary">@{user.username}</p>
          {(() => {
            const { domain } = parseFederatedUsername(user.username);
            if (!domain) return null;
            return <div className="text-[10px] leading-[1.3] text-txt-tertiary opacity-60">{t('mobile:you.homeInstance', { domain })}</div>;
          })()}
          {user.customStatus && (
            <p className="text-sm text-txt-secondary mt-1">{replaceEmojiShortcodes(user.customStatus)}</p>
          )}
          {user.bio && (
            <p className="text-sm text-txt-message mt-2 whitespace-pre-wrap">{replaceEmojiShortcodes(user.bio)}</p>
          )}
        </div>
      </div>

      {groups.map((group) => (
        <section key={group.heading ?? 'peervox'} className="mt-4 mx-4">
          {group.heading && (
            <h3 className="px-1 pb-1.5 text-xs font-semibold uppercase tracking-wide text-txt-tertiary">{group.heading}</h3>
          )}
          <div className="rounded-xl bg-surface-channel overflow-hidden">
            {group.rows.map((r, i) => (
              <button
                key={r.label}
                onClick={r.action}
                className={`w-full flex items-center gap-3 px-4 py-3.5 hover:bg-interactive-hover text-left transition-colors ${
                  i > 0 ? 'border-t border-border-soft' : ''
                }`}
              >
                <span className="text-txt-secondary">{r.icon}</span>
                <span className="text-sm text-txt-primary flex-1">{r.label}</span>
                {r.badge}
                <svg className="w-4 h-4 text-txt-tertiary" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2}>
                  <path strokeLinecap="round" strokeLinejoin="round" d="M8.25 4.5l7.5 7.5-7.5 7.5" />
                </svg>
              </button>
            ))}
          </div>
        </section>
      ))}

      {/* Log out */}
      <div className="mt-4 mx-4 mb-8 rounded-xl bg-surface-channel overflow-hidden">
        <button
          onClick={() => setShowLogoutConfirm(true)}
          className="w-full flex items-center gap-3 px-4 py-3.5 hover:bg-interactive-hover text-left transition-colors"
        >
          <svg className="w-5 h-5 text-accent-rose" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={1.5}>
            <path strokeLinecap="round" strokeLinejoin="round" d="M15.75 9V5.25A2.25 2.25 0 0013.5 3h-6a2.25 2.25 0 00-2.25 2.25v13.5A2.25 2.25 0 007.5 21h6a2.25 2.25 0 002.25-2.25V15M12 9l-3 3m0 0l3 3m-3-3h12.75" />
          </svg>
          <span className="text-sm text-accent-rose flex-1">{t('settings:nav.logOut')}</span>
        </button>
      </div>

      {showLogoutConfirm && (
        <ConfirmDialog
          isOpen={true}
          title={t('settings:nav.logOut')}
          description={t('mobile:you.logOutConfirm')}
          confirmLabel={t('settings:nav.logOut')}
          cancelLabel={t('common:actions.cancel')}
          onConfirm={() => { setShowLogoutConfirm(false); logout(); }}
          onClose={() => setShowLogoutConfirm(false)}
          variant="danger"
        />
      )}
    </div>
  );
}
