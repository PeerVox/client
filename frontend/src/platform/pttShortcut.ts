// Conversion du raccourci PTT configuré vers la syntaxe de la commande Rust
// `ptt_set_shortcut` (global-hotkey : « Ctrl+Shift+KeyV »).
//
// Le store (`keybindStore`) ne garde que le hash djb2 de `KeyboardEvent.code`
// (cf. KeybindsPanel.codeToNumeric) : on retrouve le nom par table inverse.
// Seules les touches reconnues par global-hotkey 0.7 sont listées ; tout le
// reste (souris, touche inconnue, modificateurs seuls, plusieurs touches
// principales) donne `null` = pas de raccourci global.

function djb2(code: string): number {
  let hash = 5381;
  for (let i = 0; i < code.length; i++) hash = ((hash << 5) + hash + code.charCodeAt(i)) | 0;
  return hash >>> 0;
}

const range = (n: number, f: (i: number) => string) => Array.from({ length: n }, (_, i) => f(i));

const MAIN_KEYS = [
  ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').map((c) => `Key${c}`),
  ...range(10, (i) => `Digit${i}`),
  ...range(10, (i) => `Numpad${i}`),
  ...range(24, (i) => `F${i + 1}`),
  'Backquote', 'Backslash', 'BracketLeft', 'BracketRight', 'Comma', 'Minus', 'Period', 'Quote', 'Semicolon', 'Slash',
  'Backspace', 'CapsLock', 'Enter', 'Space', 'Tab', 'Delete', 'End', 'Home', 'Insert', 'PageDown', 'PageUp',
  'PrintScreen', 'ScrollLock', 'Pause', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'NumLock', 'Escape',
  'NumpadAdd', 'NumpadDecimal', 'NumpadDivide', 'NumpadEnter', 'NumpadEqual', 'NumpadMultiply', 'NumpadSubtract',
];

const MODIFIERS: Record<string, string> = {
  ControlLeft: 'Ctrl', ControlRight: 'Ctrl',
  AltLeft: 'Alt', AltRight: 'Alt',
  ShiftLeft: 'Shift', ShiftRight: 'Shift',
  MetaLeft: 'Super', MetaRight: 'Super',
};
const MODIFIER_ORDER = ['Ctrl', 'Alt', 'Shift', 'Super'];

const MAIN_BY_HASH = new Map(MAIN_KEYS.map((c) => [djb2(c), c]));
const MODIFIER_BY_HASH = new Map(Object.entries(MODIFIERS).map(([c, m]) => [djb2(c), m]));

export interface KeybindLike { actionId: string; keys: number[]; mouseButton?: number }

/** Raccourci global pour `pushToTalk`, ou `null` s'il n'est pas représentable. */
export function pttShortcutFromKeybinds(keybinds: readonly KeybindLike[]): string | null {
  const ptt = keybinds.find((kb) => kb.actionId === 'pushToTalk');
  if (!ptt || ptt.mouseButton || ptt.keys.length === 0) return null;
  const mods = new Set<string>();
  let main: string | null = null;
  for (const hash of ptt.keys) {
    const mod = MODIFIER_BY_HASH.get(hash);
    if (mod) { mods.add(mod); continue; }
    const key = MAIN_BY_HASH.get(hash);
    if (!key || main) return null;
    main = key;
  }
  if (!main) return null;
  return [...MODIFIER_ORDER.filter((m) => mods.has(m)), main].join('+');
}
