// Where the editor's pen input comes from. Inside the Linux app WebKitGTK hands the pen over as a
// mouse, without pressure, tilt or its eraser end, so the pen comes from the GTK helper next to
// the WebView (plugin paigares-pen, docs/spikes/sp-pen-linux.md) and touch and the mouse stay on
// Pointer Events. Everywhere else, and when the helper is switched off, missing or has failed,
// the ink engine reads Pointer Events alone.
//
// The helper gives up for the session after it missed three pen contacts (the engine drew them
// from Pointer Events, so no ink is lost). The person learns that once, through the toast host,
// which holds every toast back while the pen is down and for 2 s after (plan, P5).
//
// Every editor gets a source of its own, but they share the helper's clock sync: the lecture
// opened within 30 s of the last sync subscribes without the 8 pings a first mount needs.
//
// The native helper follows the setting without an editor as well (`follow`, called by
// lib/app.svelte.ts): it starts switched on with the app, and Einstellungen is a screen of its
// own, so no source is there to hear of "Aus" (#17). With "Aus" the barrel buttons reach the
// page as a right button, which erases.

import {
  createClockSync,
  createLinuxHelperSource,
  switchPenHelper,
  tauriPenBridge,
  type LinuxHelperOptions,
  type LinuxHelperSource,
  type PenHelperMode,
  type TauriCore,
} from '@paigares/ink';
import { m } from '@paigares/i18n/messages';
import { inTauri } from './connect';
import { toasts } from './toast.svelte';

/** Whether a user agent is desktop Linux (WebKitGTK says `X11; Linux` also under Wayland). */
export function isDesktopLinux(userAgent: string): boolean {
  return /\bLinux\b/.test(userAgent) && !/\bAndroid\b/.test(userAgent);
}

export interface PenHelperEnv {
  /** Whether the helper can exist here: the Tauri app on desktop Linux. */
  available(): boolean;
  /** Tauri's `invoke` and `Channel`; loaded only where the helper is available. */
  core(): Promise<TauriCore>;
  /** Builds the source; tests pass their own to reach `onDegraded`. */
  create(options: LinuxHelperOptions): LinuxHelperSource;
  /** Tells the person that the helper is off for this session. */
  hint(): void;
}

export const appEnv: PenHelperEnv = {
  available: () => inTauri() && isDesktopLinux(navigator.userAgent),
  core: async () => (await import('@paigares/api/tauri')).tauriCore,
  create: createLinuxHelperSource,
  hint: () => toasts.show({ message: m.helper_degraded() }),
};

/** The pen helper of one window, across its editors. */
export class PenHelper {
  readonly #env: PenHelperEnv;
  /** The helper's clock against the page's, measured by whichever source came first. */
  readonly #sync = createClockSync();
  #degraded = false;
  /** The setting the native helper follows; the newest one, whatever is still under way. */
  #mode: PenHelperMode = 'auto';

  constructor(env: PenHelperEnv = appEnv) {
    this.#env = env;
  }

  /** Switches the native helper as the setting says: `off` is off, `auto` is on. */
  async follow(mode: PenHelperMode): Promise<void> {
    this.#mode = mode;
    if (!this.#env.available()) return;
    try {
      const bridge = tauriPenBridge(await this.#env.core());
      await switchPenHelper(bridge, this.#mode);
    } catch {
      // No plugin: there is no helper to switch.
    }
  }

  /**
   * The input source for an editor that mounts now, following the setting `mode`; undefined
   * where the engine's own Pointer Events source is the right one.
   */
  async source(mode: PenHelperMode): Promise<LinuxHelperSource | undefined> {
    // Once it gave up it stays off until the app restarts, and the hint is not repeated.
    if (this.#degraded || !this.#env.available()) return undefined;
    let core: TauriCore;
    try {
      core = await this.#env.core();
    } catch {
      return undefined;
    }
    return this.#env.create({
      bridge: tauriPenBridge(core),
      mode,
      sync: this.#sync,
      onDegraded: () => {
        if (this.#degraded) return;
        this.#degraded = true;
        this.#env.hint();
      },
    });
  }
}

export const penHelper = new PenHelper();
