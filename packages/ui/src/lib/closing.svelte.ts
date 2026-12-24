// Closing the window while strokes are not saved (#19; plan, 24.12.2026, "Fenster schließen und
// Speichern"). A stroke whose save failed and is tried again lives only in the page's save queue
// (lib/ink-saver.ts), and the stroke under the pen in the ink engine. So the page decides whether
// its window may go:
//
// - Nothing waits: the window closes at once.
// - Something waits: it is tried now, and the window closes as soon as all of it is saved.
// - It is not saved after CLOSE_WAIT_MS: the window stays and asks (App.svelte). The tries go on
//   behind the question, and the window closes when one works, as the person asked. "Close
//   anyway" loses what the question counts, "Keep writing" takes the close back.
// - The core refuses one of the changes for good: the window stays, and the toast says so.
//
// The app's shell asks with CLOSE_EVENT, whichever way the window is to close, and closes the
// window unless the page cancels the event (crates/app/src/closing.rs, which also closes a window
// whose page does not answer). A page in a browser only has `beforeunload` and the browser's own
// question: it asks while something waits, and never otherwise.

/** Fired on the window by the shell; cancelled, the window stays for now. */
export const CLOSE_EVENT = 'paigares:close';
/** How long the window waits for the saves before it asks. */
export const CLOSE_WAIT_MS = 3_000;

/** What is not saved; `AppState` (lib/app.svelte.ts) is the one of the app. */
export interface Saves {
  /** Ends the stroke under the pen and tries every save now; how many changes wait for it. */
  hurrySaves(): number;
  /** Resolves when nothing waits any more: false when the core refused a change for good. */
  saved(): Promise<boolean>;
}

export class Closing {
  /** The changes the window would lose, while it asks about them; 0 while it does not ask. */
  unsaved = $state(0);
  readonly #saves: Saves;
  readonly #close: () => Promise<void>;
  readonly #wait: (ms: number) => Promise<void>;
  /** The close the window waits with; the person can take it back. */
  #asked: symbol | undefined;
  #anyway = false;

  /** `close` closes the window for good; `wait` is `setTimeout` unless a test brings its own. */
  constructor(
    saves: Saves,
    close: () => Promise<void>,
    wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)),
  ) {
    this.#saves = saves;
    this.#close = close;
    this.#wait = wait;
  }

  /** Listens for the shell, and in a browser for the page being left. Answers how to stop. */
  attach(browser: boolean): () => void {
    const close = (event: Event) => {
      if (this.request()) event.preventDefault();
    };
    const leave = (event: Event) => {
      if (this.#saves.hurrySaves() > 0) event.preventDefault();
    };
    addEventListener(CLOSE_EVENT, close);
    if (browser) addEventListener('beforeunload', leave);
    return () => {
      removeEventListener(CLOSE_EVENT, close);
      if (browser) removeEventListener('beforeunload', leave);
    };
  }

  /**
   * The window is to close. True when it has to stay for now: it closes by itself once everything
   * is saved. Another request meanwhile tries the saves again and changes nothing else; only the
   * question gives strokes up.
   */
  request(): boolean {
    if (this.#anyway || this.#saves.hurrySaves() === 0) return false;
    if (!this.#asked) void this.#closeSaved((this.#asked = Symbol()));
    return true;
  }

  /** The person keeps writing: the window stays, and the saves go on as before. */
  stay(): void {
    this.#asked = undefined;
    this.unsaved = 0;
  }

  /** The person gives up what is not saved. Never rejects: the next request closes too. */
  async anyway(): Promise<void> {
    this.#anyway = true;
    await this.#close().catch(() => {});
  }

  async #closeSaved(asked: symbol): Promise<void> {
    const saved = this.#saves.saved();
    const late = this.#wait(CLOSE_WAIT_MS).then(() => 'late' as const);
    if ((await Promise.race([saved, late])) === 'late' && this.#asked === asked) {
      // Also a stroke begun since: the question comes with the pen up.
      this.unsaved = this.#saves.hurrySaves();
    }
    const all = await saved;
    if (this.#asked !== asked) return;
    this.stay();
    // In the microtasks of the last answer: no new stroke can begin in between.
    if (all) await this.#close().catch(() => {});
  }
}
