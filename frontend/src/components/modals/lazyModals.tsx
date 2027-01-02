import { Suspense, useState, type ComponentType } from 'react';
import { useUIStore } from '../../stores/uiStore';
import { Modal } from '../ui/Modal';
import { lazyPanel, PanelLoadBoundary, SettingsPanelLoadFailed } from './lazySettingsPanels';

// The modals `AppLayout` mounts for the whole session, loaded the first time
// each one opens: none is needed to draw the first screen. Importing one of
// these files statically from the main chunk's import graph would pull it back.

/**
 * Mounts a modal the first time `activeModal` names it, then keeps it mounted,
 * as the eager modal was, so a form closed half-filled is still there.
 */
export function lazyModal<M>(name: string, load: () => Promise<M>, pick: (module: M) => ComponentType) {
  const Loaded = lazyPanel(load, pick);
  return function LazyModal() {
    const isOpen = useUIStore((s) => s.activeModal === name);
    const closeModal = useUIStore((s) => s.closeModal);
    const [opened, setOpened] = useState(isOpen);
    if (isOpen && !opened) setOpened(true);
    if (!opened) return null;
    return (
      <PanelLoadBoundary fallback={<Modal isOpen={isOpen} onClose={closeModal}><SettingsPanelLoadFailed /></Modal>}>
        <Suspense fallback={null}><Loaded /></Suspense>
      </PanelLoadBoundary>
    );
  };
}

export const CreateSpaceModal = lazyModal('createSpace', () => import('./CreateSpace'), (m) => m.CreateSpaceModal);
export const JoinSpaceModal = lazyModal('joinSpace', () => import('./JoinSpace'), (m) => m.JoinSpaceModal);
export const CreateChannelModal = lazyModal('createChannel', () => import('./CreateChannel'), (m) => m.CreateChannelModal);
export const CreateCategoryModal = lazyModal('createCategory', () => import('./CreateCategory'), (m) => m.CreateCategoryModal);
export const InviteModal = lazyModal('invite', () => import('./InviteModal'), (m) => m.InviteModal);
export const UserSettingsModal = lazyModal('userSettings', () => import('./UserSettings'), (m) => m.UserSettingsModal);
export const SpaceSettingsModal = lazyModal('spaceSettings', () => import('./SpaceSettings'), (m) => m.SpaceSettingsModal);
export const ChannelSettingsModal = lazyModal('channelSettings', () => import('./ChannelSettingsModal'), (m) => m.ChannelSettingsModal);
export const CategorySettingsModal = lazyModal('categorySettings', () => import('./CategorySettingsModal'), (m) => m.CategorySettingsModal);
export const NewDmModal = lazyModal('newDm', () => import('./NewDmModal'), (m) => m.NewDmModal);
export const AddDmMemberModal = lazyModal('addDmMember', () => import('./AddDmMemberModal'), (m) => m.AddDmMemberModal);
export const GroupDmSettings = lazyModal('groupDmSettings', () => import('./GroupDmSettings'), (m) => m.GroupDmSettings);
export const ConnectAndJoinModal = lazyModal('connectAndJoin', () => import('./ConnectAndJoinModal'), (m) => m.ConnectAndJoinModal);
export const MemberRolesModal = lazyModal('memberRoles', () => import('./MemberRolesModal'), (m) => m.MemberRolesModal);
