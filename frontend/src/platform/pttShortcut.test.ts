import { describe, expect, it } from 'vitest';
import { pttShortcutFromKeybinds } from './pttShortcut';

// Même hash que KeybindsPanel.codeToNumeric (djb2 de KeyboardEvent.code).
const h = (code: string) => {
  let x = 5381;
  for (let i = 0; i < code.length; i++) x = ((x << 5) + x + code.charCodeAt(i)) | 0;
  return x >>> 0;
};
const ptt = (codes: string[], mouseButton?: number) => [{ actionId: 'pushToTalk', keys: codes.map(h), mouseButton }];

describe('pttShortcutFromKeybinds', () => {
  it('touche seule', () => expect(pttShortcutFromKeybinds(ptt(['KeyV']))).toBe('KeyV'));
  it('modificateurs ordonnés puis touche, quel que soit l\'ordre stocké', () => {
    expect(pttShortcutFromKeybinds(ptt(['ShiftLeft', 'KeyV', 'ControlRight']))).toBe('Ctrl+Shift+KeyV');
    expect(pttShortcutFromKeybinds(ptt(['MetaLeft', 'AltLeft', 'F5']))).toBe('Alt+Super+F5');
  });
  it('autres actions ignorées, absence de PTT = null', () => {
    expect(pttShortcutFromKeybinds([{ actionId: 'toggleMute', keys: [h('KeyM')] }])).toBeNull();
    expect(pttShortcutFromKeybinds([])).toBeNull();
  });
  it('non représentable = null (souris, modificateurs seuls, deux touches, touche inconnue, hash inconnu)', () => {
    expect(pttShortcutFromKeybinds(ptt(['KeyV'], 3))).toBeNull();
    expect(pttShortcutFromKeybinds(ptt(['ControlLeft', 'ShiftLeft']))).toBeNull();
    expect(pttShortcutFromKeybinds(ptt(['KeyA', 'KeyB']))).toBeNull();
    expect(pttShortcutFromKeybinds(ptt(['IntlBackslash']))).toBeNull();
    expect(pttShortcutFromKeybinds([{ actionId: 'pushToTalk', keys: [12345] }])).toBeNull();
    expect(pttShortcutFromKeybinds(ptt([]))).toBeNull();
  });
});
