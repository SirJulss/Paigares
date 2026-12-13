// The state one window shares across its screens: the backend and its session (one undo journal
// per window, docs/api/test1.md §5), the preferences, the undo state, and the app's clipboard of
// copied strokes. Screens read it; only this module talks to the core about these.

import {
  BackendError,
  IdGenerator,
  type ApiEvent,
  type Backend,
  type InkRecord,
  type OpName,
  type Prefs,
  type PrefsSet,
  type Req,
  type Res,
  type SessionId,
  type Topic,
  type UndoResult,
  type UndoState,
} from '@paigares/api';
import { LOCALE_STORAGE_KEY, type Locale } from './locale';
import { router } from './router.svelte';
import { pageTarget, type PageTarget } from './undo-target';
import {
  readThemePrefs,
  resolveTheme,
  THEME_STORAGE_KEY,
  type ThemeIndex,
  type ThemePrefs,
} from './theme';

/** How long after closing the app reopens the last page (plan, "Start"). */
export const REOPEN_MS = 2 * 60 * 60 * 1000;

/** Handles the result of an undo or redo where it happened; false to let the app navigate. */
export type UndoHandler = (result: UndoResult) => boolean | Promise<boolean>;

function storage(): Storage | undefined {
  try {
    return localStorage;
  } catch {
    return undefined;
  }
}

/** The language the stored choice resolves to on this system. */
function resolveLanguage(choice: Prefs['language']): Locale {
  if (choice === 'de' || choice === 'en') return choice;
  const system = (navigator.languages ?? [navigator.language]).find((l) => /^(de|en)\b/.test(l));
  return system?.startsWith('de') ? 'de' : 'en';
}

/**
 * A deep copy of JSON-shaped data: arrays and objects are rebuilt, so a Svelte proxy anywhere
 * inside becomes a plain value ($state.snapshot does the same, but only in the browser build;
 * this one also runs under Vitest). Bytes and other non-plain objects are kept as they are.
 */
export function plainData(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(plainData);
  if (typeof value !== 'object' || value === null || ArrayBuffer.isView(value)) return value;
  const proto: unknown = Object.getPrototypeOf(value);
  if (proto !== Object.prototype && proto !== null) return value;
  const copy: Record<string, unknown> = {};
  for (const [key, entry] of Object.entries(value)) copy[key] = plainData(entry);
  return copy;
}

/**
 * The window's door to the core. Arguments leave as plain data: screens build them from reactive
 * state (a pen list copied from `app.prefs`), and a Svelte proxy cannot be cloned by the
 * MockBackend nor should it reach IPC. Ink payloads pass as they are, so no bytes are copied. A
 * call that names a session waits until the window's session is open; one made before that,
 * with the empty id, gets the opened id.
 */
export class SessionGate implements Backend {
  readonly #inner: Backend;
  readonly #session: Promise<SessionId>;

  constructor(inner: Backend, session: Promise<SessionId>) {
    this.#inner = inner;
    this.#session = session;
    // A failed open rejects the calls that need it; nobody else has to hear of it.
    session.catch(() => {});
  }

  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    const { payload, ...rest } = args as Record<string, unknown>;
    const plain = plainData(rest) as Record<string, unknown>;
    if (payload !== undefined) plain['payload'] = payload;
    if ('session' in plain) {
      const session = await this.#session;
      if (plain['session'] === '') plain['session'] = session;
    }
    return this.#inner.call(name, plain as Req<K>);
  }

  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    return this.#inner.events(topics, onEvent);
  }
}

export class AppState {
  backend: Backend | undefined = $state.raw();
  session: SessionId = $state('');
  prefs: Prefs | undefined = $state();
  undo: UndoState = $state({ can_undo: false, can_redo: false });
  /** Strokes copied with the lasso; Einfügen pastes them. */
  clipboard: InkRecord[] | undefined = $state.raw();
  /** The scroll target of an undo that opened another lecture. */
  pendingReveal: PageTarget | undefined;
  readonly ids = new IdGenerator();

  /** The backend; main.ts connects it before the screens mount, so it is always there for them. */
  get core(): Backend {
    if (!this.backend) throw new Error('the backend is not connected yet');
    return this.backend;
  }
  /** The preferences could not be loaded; Einstellungen shows the error and Erneut versuchen. */
  prefsFailed = $state(false);
  #themes: ThemeIndex | undefined;
  #locale: Locale = 'en';
  #undoHandler: UndoHandler | undefined;
  #prefsLoad: Promise<void> | undefined;

  /**
   * Connects the backend at once and then opens the session and loads the preferences. The
   * screens mount without waiting (each shows its header at once and its own skeleton until its
   * data is there); a call that names the session waits until it is open ({@link SessionGate}).
   * Theme and language already come from local storage (main.ts).
   */
  async start(backend: Backend, locale: Locale, themes: ThemeIndex): Promise<void> {
    this.#themes = themes;
    this.#locale = locale;
    const opened = backend.call('session.open', {}).then((o) => o.session);
    this.backend = new SessionGate(backend, opened);
    const prefs = this.loadPrefs();
    try {
      this.session = await opened;
    } catch {
      // Every call that needs the session fails with the same error; the screens show it.
      return prefs;
    }
    backend.events([{ topic: 'prefs' }, { topic: 'session', session: this.session }], (event) => {
      if (event.type === 'prefs_changed') this.#applyPrefs(event.prefs, true);
      if (event.type === 'undo_changed' && event.session === this.session) this.undo = event.undo;
    });
    addEventListener('pagehide', () => {
      void backend.call('session.close', { session: this.session }).catch(() => {});
    });
    await prefs;
  }

  /**
   * Loads the preferences; a second call while one runs joins it. On failure the screens keep
   * the defaults of the ink engine and Einstellungen shows the error.
   */
  loadPrefs(): Promise<void> {
    this.#prefsLoad ??= this.#loadPrefs().finally(() => {
      this.#prefsLoad = undefined;
    });
    return this.#prefsLoad;
  }

  async #loadPrefs(): Promise<void> {
    this.prefsFailed = false;
    try {
      const prefs = await this.core.call('prefs.get', {});
      this.#applyPrefs(await this.#reconcile(prefs), false);
    } catch {
      this.prefsFailed = this.prefs === undefined;
    }
  }

  /**
   * At start the app reopens the last page when it was left less than 2 h ago (plan, "Start";
   * docs/api/test1.md §6.8), unless the address already names a place. It runs while the
   * library mounts; main.ts asks first, so a fast core answers before the library's list does.
   */
  async resume(now = Date.now()): Promise<void> {
    if (!this.backend || router.route.name !== 'library' || location.hash.length > 2) return;
    try {
      const { position } = await this.backend.call('position.last', {});
      if (!position || now - position.at >= REOPEN_MS) return;
      // The library is already on screen: someone who went elsewhere meanwhile stays there.
      if (router.route.name !== 'library' || location.hash.length > 2) return;
      router.go(
        { name: 'editor', course: position.course, section: position.section, page: position.page },
        { replace: true },
      );
    } catch {
      // The library is a fine place to start.
    }
  }

  /** Changes preferences; the answer is the whole new set. */
  async setPrefs(patch: PrefsSet): Promise<void> {
    if (!this.backend) return;
    const prefs = await this.backend.call('prefs.set', patch);
    this.#applyPrefs(prefs, true);
  }

  /** Rückgängig and Wiederholen for the whole window. */
  async step(kind: 'undo' | 'redo'): Promise<void> {
    if (!this.backend) return;
    const result = await this.backend.call(kind === 'undo' ? 'edit.undo' : 'edit.redo', {
      session: this.session,
    });
    this.undo = result.undo;
    if (!result.applied) return;
    if (this.#undoHandler && (await this.#undoHandler(result))) return;
    const at = result.location;
    if (!at) return;
    if (at.at === 'library') router.go({ name: 'library' });
    else if (at.at === 'course') router.go({ name: 'course', course: at.course });
    else {
      this.pendingReveal = pageTarget(result);
      router.go({ name: 'editor', course: at.course, section: at.section, page: at.page });
    }
  }

  /** The editor takes undo results of its own lecture; the returned function releases it. */
  handleUndo(handler: UndoHandler): () => void {
    this.#undoHandler = handler;
    return () => {
      if (this.#undoHandler === handler) this.#undoHandler = undefined;
    };
  }

  /** Remembers the undo state a command answered with. */
  noteUndo(undo: UndoState) {
    this.undo = undo;
  }

  /**
   * At start the device's own choices win: the language and the theme are cached in local
   * storage, so the first paint already uses them (main.ts), and a fresh backend learns them.
   */
  async #reconcile(prefs: Prefs): Promise<Prefs> {
    const store = storage();
    const patch: PrefsSet = {};
    const language = store?.getItem(LOCALE_STORAGE_KEY);
    if ((language === 'de' || language === 'en') && prefs.language !== language) {
      patch.language = language;
    }
    const theme = readThemePrefs(store?.getItem(THEME_STORAGE_KEY) ?? null);
    const appearance = theme.appearance === 'system' ? 'auto' : theme.appearance;
    if (appearance && appearance !== prefs.appearance) patch.appearance = appearance;
    if (theme.light && theme.light !== prefs.theme_light) patch.theme_light = theme.light;
    if (theme.dark && theme.dark !== prefs.theme_dark) patch.theme_dark = theme.dark;
    if (Object.keys(patch).length === 0 || !this.backend) return prefs;
    try {
      return await this.backend.call('prefs.set', patch);
    } catch (error) {
      if (error instanceof BackendError) return prefs;
      throw error;
    }
  }

  #applyPrefs(prefs: Prefs, fromChange: boolean) {
    this.prefs = prefs;
    const store = storage();
    // The theme: cached for the next first paint, applied now.
    const cached: ThemePrefs = {
      appearance: prefs.appearance === 'auto' ? 'system' : prefs.appearance,
      light: prefs.theme_light,
      dark: prefs.theme_dark,
    };
    store?.setItem(THEME_STORAGE_KEY, JSON.stringify(cached));
    if (this.#themes) {
      const dark = matchMedia('(prefers-color-scheme: dark)').matches;
      document.documentElement.dataset['theme'] = resolveTheme(cached, dark, this.#themes);
    }
    // The language: messages are read once, so a different language needs a reload.
    if (prefs.language === 'system') store?.removeItem(LOCALE_STORAGE_KEY);
    else store?.setItem(LOCALE_STORAGE_KEY, prefs.language);
    if (fromChange && resolveLanguage(prefs.language) !== this.#locale) location.reload();
  }
}

export const app = new AppState();
