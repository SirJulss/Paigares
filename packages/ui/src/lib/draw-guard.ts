// A slide that takes the window down with it must not do so again at every start (security review
// of 23 December 2026: a small PDF with huge images runs the webview out of memory, the app
// reopens the last page, and the slide is drawn again). A mark in the browser's storage goes in
// before pdf.js draws a slide and out when it is done, however that ends. A mark found where
// nothing is being drawn is a draw that never ended.

/** The draws of a slide that may end with the window before the slide is left out. */
const DEATHS_MAX = 2;
/** After this the slide is tried again: an update, or more free memory, may have helped. */
const FORGET_MS = 24 * 60 * 60 * 1000;
const PREFIX = 'paigares-drawing:';

export class DrawGuard {
  readonly #storage: () => Storage | undefined;
  readonly #now: () => number;
  /** The slides this window draws now, and how many ask for each (editor and previews). */
  readonly #drawing = new Map<string, number>();

  constructor(storage: () => Storage | undefined, now: () => number = Date.now) {
    this.#storage = storage;
    this.#now = now;
  }

  /** Before `key` is drawn. False: its last draws took the window down, so leave it out. */
  begin(key: string): boolean {
    const running = this.#drawing.get(key) ?? 0;
    if (running === 0) {
      const deaths = this.#deaths(key);
      if (deaths >= DEATHS_MAX) return false;
      this.#write((s) => s.setItem(PREFIX + key, `${deaths + 1} ${this.#now()}`));
    }
    this.#drawing.set(key, running + 1);
    return true;
  }

  /** The draw came to an end: drawn, failed or given up. */
  end(key: string): void {
    const running = this.#drawing.get(key) ?? 0;
    if (running > 1) {
      this.#drawing.set(key, running - 1);
      return;
    }
    this.#drawing.delete(key);
    this.#write((s) => s.removeItem(PREFIX + key));
  }

  /** The window closes or loads anew in the ordinary way: what it was drawing is not at fault. */
  leave(): void {
    for (const key of this.#drawing.keys()) this.#write((s) => s.removeItem(PREFIX + key));
  }

  /** How many draws of `key` in a row never ended, as far as the last day tells. */
  #deaths(key: string): number {
    let mark: string | null | undefined;
    try {
      mark = this.#storage()?.getItem(PREFIX + key);
    } catch {
      return 0;
    }
    const [deaths, at] = (mark ?? '').split(' ').map(Number);
    if (!deaths || !at || this.#now() - at >= FORGET_MS) return 0;
    return deaths;
  }

  #write(change: (storage: Storage) => void): void {
    try {
      const storage = this.#storage();
      if (storage) change(storage);
    } catch {
      // Storage that is full or switched off: the slide is drawn without the guard.
    }
  }
}

/** The one guard of the window: the editor and the previews draw the same slides. */
export const drawGuard = new DrawGuard(() =>
  typeof localStorage === 'undefined' ? undefined : localStorage,
);

if (typeof addEventListener === 'function') addEventListener('pagehide', () => drawGuard.leave());
