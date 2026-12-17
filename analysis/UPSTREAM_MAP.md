# UPSTREAM_MAP — Cartographie des composants graphiques upstream

Source : https://github.com/TheZwiss/backspace
Clone local : /home/ai/projects/backspace-upstream
Version : v1.12.0 (2026-11-25)

## Composants upstream (361 fichiers .tsx)

### Auth (4 composants)
- LoginPage.tsx — écran de connexion
- RegisterPage.tsx — écran d'inscription
- AuthNavigationLinks.tsx — navigation entre login/register

### Chat (84 composants)
- MessageList.tsx — liste des messages
- MessageInput.tsx — compositeur de messages
- Message.tsx — message individuel
- MessageList.jump.test.tsx — jump-to-message
- MessageList.anchor.test.tsx —ancres de défilement
- TypingIndicator.tsx — indicateur de frappe
- MentionTextarea.tsx — textarea avec mentions
- EmojiPicker.tsx — sélecteur d'emoji
- ReactionPill.tsx — pastille de réaction
- ReactionPickerPopover.tsx — sélecteur de réaction
- MarkdownRenderer.tsx — rendu markdown
- EmbedRenderer.tsx — rendu embeds
- AttachmentRenderer.tsx — rendu pièces jointes
- StickerMessage.tsx — message sticker
- StickerPicker.tsx — sélecteur de sticker
- ChannelSystemMessage.tsx — message système
- SystemMessage.tsx — message système général
- DmDeletedNotice.tsx — notice DM supprimé
- FriendsPage.tsx — page amis
- ExplorePage.tsx — page exploration
- SearchPopover.tsx — popover recherche

### Layout (63 composants)
- AppLayout.tsx — layout principal
- ChannelSidebar.tsx — sidebar canaux
- SpaceSidebar.tsx — sidebar espaces
- MemberSidebar.tsx — sidebar membres
- MemberList.tsx — liste membres
- DmListItem.tsx — item liste DM
- DmRosterPanel.tsx — panneau roster DM
- MainContent.tsx — contenu principal
- RightPanel.tsx — panneau droit
- TransferIndicator.tsx — indicateur transfert
- MobileBottomNav.tsx — navigation mobile bas
- MobileShell.tsx — shell mobile
- MobileChatScreen.tsx — écran chat mobile
- MobileDmsScreen.tsx — écran DM mobile
- MobileSettingsScreen.tsx — écran paramètres mobile

### Voice (27 composants)
- VoiceChatPanel.tsx — panneau chat vocal
- VoiceControlBar.tsx — barre contrôles vocaux
- VoiceControls.tsx — contrôles vocaux
- VoiceGrid.tsx — grille vocale
- VoiceUserRow.tsx — ligne utilisateur vocal
- VoiceUser.tsx — utilisateur vocal
- SoundController.tsx — contrôleur son
- StreamTile.tsx — tuile stream
- IncomingCallModal.tsx — modal appel entrant
- ScreenShareSettingsPopover.tsx — popover paramètres partage écran
- ScreenShareSetup.tsx — configuration partage écran
- PictureInPicture.test.tsx — picture-in-picture

### Notifications (6 composants)
- ChannelNotificationPopover.tsx — popover notifications canal
- NotificationSettingsModal.tsx — modal paramètres notifications
- ChannelNotificationButton.tsx — bouton notifications canal
- ChannelMutedIndicator.tsx — indicateur canal muet
- NotificationSettingsControls.tsx — contrôles paramètres notifications

### Modals (95 composants)
- settingsPanels/ — panneaux paramètres
- spaceSettingsPanels/ — panneaux paramètres espace
- instanceSettingsPanels/ — panneaux paramètres instance

### UI (52 composants)
- Composants réutilisables (boutons, inputs, etc.)

## Correspondance avec Rust (crates/ui/src/)

### À porter en priorité
1. LoginPage.tsx → crates/ui/src/app.rs (écran connexion)
2. MessageList.tsx → crates/ui/src/state.rs (liste messages)
3. MessageInput.tsx → crates/ui/src/state.rs (compositeur)
4. ChannelSidebar.tsx → crates/ui/src/state.rs (sidebar canaux)
5. SpaceSidebar.tsx → crates/ui/src/state.rs (sidebar espaces)
6. MemberSidebar.tsx → crates/ui/src/state.rs (sidebar membres)
7. VoiceChatPanel.tsx → crates/media/src/ (contrôles vocaux)

### Déjà fonctionnels (à préserver)
- État Elm pur dans state.rs
- Navigation espaces/canaux
- Envoi/réception messages
- DM de base

## Validation

- Comparer systématiquement les écrans du client Rust avec ceux du client upstream
- Tester les deux clients sur la même instance Backspace de test
- Ne pas valider la V1.0.0 sur la seule base des tests unitaires
- La V1 doit offrir une expérience utilisateur et une couverture fonctionnelle comparables

VERDICT: COMPLETE — cartographie upstream établie, correspondances identifiées.