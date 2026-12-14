// Shortcuts of the registry: `Mod+Shift+Z`, `Alt+ArrowLeft`, `E`, `Delete`. `Mod` is Ctrl, or ⌘ on
// macOS and iPadOS. Single keys without a modifier only fire while no text field has focus
// (WCAG 2.1.4); the editor also requires its page region or the bar to be the target.

export interface KeyNames {
  mod: string;
  shift: string;
  alt: string;
  delete: string;
  escape: string;
}

const APPLE = /Mac|iPhone|iPad/.test(globalThis.navigator?.platform ?? '');

const parts = (shortcut: string) => shortcut.split('+').filter((p) => p !== '');

/** Whether a key event is the shortcut. */
export function matches(event: KeyboardEvent, shortcut: string, apple = APPLE): boolean {
  const keys = shortcut.endsWith('++') ? [...parts(shortcut), '+'] : parts(shortcut);
  const key = keys.at(-1) ?? '';
  const wantMod = keys.includes('Mod');
  const wantShift = keys.includes('Shift');
  const wantAlt = keys.includes('Alt');
  const mod = apple ? event.metaKey : event.ctrlKey;
  if (mod !== wantMod || event.altKey !== wantAlt) return false;
  if ((apple ? event.ctrlKey : event.metaKey) === true) return false;
  // `=` and `-` sit on different keys per layout; the character decides, not the key code.
  if (key.length === 1 && !/[a-z]/i.test(key)) return event.key === key;
  if (event.shiftKey !== wantShift) return false;
  return event.key.toLowerCase() === key.toLowerCase();
}

/** A shortcut as people read it: `Strg+Umschalt+Z`, `⌘⇧Z`, `Alt+←`. */
export function describe(shortcut: string, names: KeyNames, apple = APPLE): string {
  const keys = parts(shortcut).map((k) => {
    switch (k) {
      case 'Mod':
        return apple ? '⌘' : names.mod;
      case 'Shift':
        return apple ? '⇧' : names.shift;
      case 'Alt':
        return apple ? '⌥' : names.alt;
      case 'ArrowLeft':
        return '←';
      case 'Delete':
        return names.delete;
      case 'Escape':
        return names.escape;
      default:
        return k.length === 1 ? k.toUpperCase() : k;
    }
  });
  return keys.join(apple ? '' : '+');
}

/** Whether a key event comes from a place where typing goes into text. */
export function typingIn(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  if (target instanceof HTMLInputElement) {
    return !['button', 'checkbox', 'radio', 'range', 'submit', 'reset'].includes(target.type);
  }
  return false;
}
