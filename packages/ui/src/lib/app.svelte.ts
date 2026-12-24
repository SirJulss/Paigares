// The state one window shares across its screens: the backend and its session (one undo journal
// per window, docs/api/test1.md §5), the preferences, the undo state, and the app's clipboard of
// copied strokes. Screens read it; only this module talks to the core about these.
//
// Two rules of the pen path live here as well (CLAUDE.md §3):
// - Nothing the core answers or announces is written to the state while the pen is down
//   (`AppState.pen`, which the editor feeds): the bars and the theme follow at the lift, in the
//   order the news came. Outside the editor there is no pen and nothing waits.
// - Rückgängig, Wiederholen and the editor's other journal commands go to the core one at a
//   time and behind the save queues of the editor (lib/ink-saver.ts), so the journal has the
//   steps in the order the person acted and an undo takes back what the person sees as last.
//   For the same reason a press made before the screen has followed the press before it is
//   not a second step (`AppState.step`).

import {
  BackendError,
  IdGenerator,
  OPS,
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
  type TrashItem,
  type UndoResult,
  type UndoState,
} from '@paigares/api';
import { PenGate, type SaveQueue } from './ink-saver';
import { LOCALE_STORAGE_KEY, type Locale } from './locale';
import { penHelper } from './pen-source';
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

/** An undo or redo the person asked for, until the screen has followed it. */
interface Step {
  readonly kind: 'undo' | 'redo';
  /** It has gone to the core and cannot be taken back any more. */
  sent: boolean;
  /** The other button was pressed while it waited: it does not run. */
  takenBack: boolean;
  /** Ends when the screen has followed the step, or when it turned out not to run. */
  shown: Promise<void>;
}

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
  readonly #onJournal: (() => void) | undefined;

  /** `onJournal` hears of every answered command that changed the window's undo journal. */
  constructor(inner: Backend, session: Promise<SessionId>, onJournal?: () => void) {
    this.#inner = inner;
    this.#session = session;
    this.#onJournal = onJournal;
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
    const answer = await this.#inner.call(name, plain as Req<K>);
    // Before the caller goes on, so a mark it takes now includes its own step.
    if (OPS[name].undo || name === 'edit.undo' || name === 'edit.redo') this.#onJournal?.();
    return answer;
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
  /**
   * Whether the pen is on the page. The editor sets it from the ink engine's `pen` event and
   * lifts it when it closes; every other screen has no pen, so there it is always up.
   */
  readonly pen = new PenGate();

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
  /** State writes that arrived while the pen was down, oldest first. */
  #held: (() => void)[] = [];
  /** The save queues a step of the journal has to pass; see {@link behindSaves}. */
  #queues: SaveQueue[] = [];
  /** The preferences as the core last answered or announced them; see {@link setPrefs}. */
  #stored: Prefs | undefined;
  /** The changes of preferences the core has not answered yet, oldest first. */
  #unsaved: PrefsSet[] = [];
  /** Ends when the core has answered the last command sent in its turn. Never rejects. */
  #turns: Promise<void> = Promise.resolve();
  /** Ends when the screen has followed that step. Never rejects. */
  #stepsShown: Promise<void> = Promise.resolve();
  /** The latest undo or redo the screen has not followed yet; see {@link step}. */
  #stepping: Step | undefined;
  /** Counts the answered commands that changed the journal; see {@link journalMark}. */
  #journal = 0;

  /**
   * Where the journal stands: it changes with every step that joins it and every undo or redo.
   * A toast takes it right after the answer of its command, for {@link undoStep}.
   */
  get journalMark(): number {
    return this.#journal;
  }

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
    this.backend = new SessionGate(backend, opened, () => this.#journal++);
    const prefs = this.loadPrefs();
    try {
      this.session = await opened;
    } catch {
      // Every call that needs the session fails with the same error; the screens show it.
      return prefs;
    }
    backend.events([{ topic: 'prefs' }, { topic: 'session', session: this.session }], (event) => {
      // An event of one stroke may arrive in the middle of the next: it waits for the lift.
      if (event.type === 'prefs_changed') {
        this.#whenUp(() => this.#applyPrefs(event.prefs, true));
      }
      if (event.type === 'undo_changed' && event.session === this.session) {
        this.#whenUp(() => (this.undo = event.undo));
      }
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
    // Asked for at the start and from Einstellungen, where no pen is down; the answer may
    // still arrive after the editor opened and a stroke began.
    this.prefsFailed = false;
    try {
      const prefs = await this.#reconcile(await this.core.call('prefs.get', {}));
      await this.#written(() => this.#applyPrefs(prefs, false));
    } catch {
      await this.#written(() => (this.prefsFailed = this.prefs === undefined));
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

  /**
   * Changes preferences. The change shows at once, so a second one that starts from what is
   * shown keeps the first: Stiftart and then Farbe, while the core still saved the Stiftart,
   * lost it (code review of 23 December 2026). The answer is the whole new set and decides; when
   * the core refuses, the change goes again and every control shows its stored value, and the
   * promise rejects for the caller to say so. The theme, the caches and the language follow the
   * answer only. It resolves once the answer is the window's state, which is at the lift when it
   * arrives under the pen.
   */
  async setPrefs(patch: PrefsSet): Promise<void> {
    if (!this.backend) return;
    await this.pen.up();
    this.#unsaved.push(patch);
    this.#showPrefs();
    const over = () => this.#unsaved.splice(this.#unsaved.indexOf(patch), 1);
    let prefs: Prefs;
    try {
      prefs = await this.backend.call('prefs.set', patch);
    } catch (error) {
      await this.#written(() => {
        over();
        this.#showPrefs();
      });
      throw error;
    }
    await this.#written(() => {
      over();
      this.#applyPrefs(prefs, true);
    });
  }

  /** The window's preferences: what the core stores, under the changes it has not answered. */
  #showPrefs() {
    if (!this.#stored) return;
    const prefs: Prefs = { ...this.#stored };
    for (const patch of this.#unsaved) {
      const set = Object.entries(patch).filter(
        ([, value]) => value !== undefined && value !== null,
      );
      Object.assign(prefs, Object.fromEntries(set));
    }
    if (prefs.pen_helper !== this.prefs?.pen_helper) void penHelper.follow(prefs.pen_helper);
    this.prefs = prefs;
  }

  /**
   * Rückgängig and Wiederholen for the whole window. A step takes its place now
   * ({@link inTurn}; pressed while the pen is down, at the lift, behind the stroke being
   * written): it goes to the core when everything written before it is saved, and it
   * waits with that while saving fails (the editor's toast says so). What is written after the
   * step is sent after the core answered it. A step behind an operation the core refused does
   * not run: the refusal already took back what the person meant, and the step would take back
   * something older.
   *
   * One press takes back one thing the person sees. Until the screen has followed a step it
   * shows what it showed at the press, and a step that waits for a save can wait long, so a
   * press in that time is not a new step:
   * - the same button again joins the step that is under way. Three presses while a stroke
   *   waits for its save are one undo, of that stroke, and nothing older goes with it;
   * - the other button takes a step back that has not gone to the core yet, and neither runs
   *   (Rückgängig, then Wiederholen: the stroke stays). When the step is already at the core,
   *   the other button is a step of its own behind it.
   *
   * The screen follows each step after the one before it. The save queues wait only for the
   * core's answer, never for the screen.
   */
  step(kind: 'undo' | 'redo'): Promise<void> {
    return this.#step(kind);
  }

  /**
   * The Rückgängig of a toast: takes back the step the toast names. That is an undo only while
   * the journal stands where it stood after that step (`mark`, {@link journalMark}), checked in
   * the step's turn, after the strokes written before the press are saved. Once anything joined
   * the journal since (a stroke, Mitschreiben) or an undo or redo ran, `instead` runs in the
   * turn: the command that takes back that one thing (a restore for a trash), so the newer step
   * stays (review finding ui-screens-2). `instead` calls the core directly, never `inTurn`.
   */
  undoStep(mark: number, instead: () => Promise<void>): Promise<void> {
    return this.#step('undo', { mark, instead });
  }

  /** An `instead` for {@link undoStep}: brings a trashed course, lecture or page back. */
  async restore(target: TrashItem['target']): Promise<void> {
    const restored = await this.core.call('trash.restore', { session: this.session, target });
    this.noteUndo(restored.undo);
  }

  #step(
    kind: 'undo' | 'redo',
    only?: { mark: number; instead: () => Promise<void> },
  ): Promise<void> {
    const backend = this.backend;
    if (!backend) return Promise.resolve();
    const under = this.#stepping;
    // A toast's press names its step: it neither joins nor takes back a step under way.
    if (!only && under?.kind === kind) return under.shown;
    if (!only && under && !under.sent) {
      under.takenBack = true;
      this.#stepping = undefined;
      return Promise.resolve();
    }
    const step: Step = { kind, sent: false, takenBack: false, shown: Promise.resolve() };
    const answer = this.#inTurn(async (saved) => {
      if (!saved || step.takenBack) return undefined;
      step.sent = true;
      if (only && this.#journal !== only.mark) {
        await only.instead();
        return undefined;
      }
      const result = await backend.call(kind === 'undo' ? 'edit.undo' : 'edit.redo', {
        session: this.session,
      });
      await this.#written(() => (this.undo = result.undo));
      return result;
    });
    step.shown = this.#showStep(answer, this.#stepsShown).finally(() => {
      if (this.#stepping === step) this.#stepping = undefined;
    });
    this.#stepping = step;
    this.#stepsShown = step.shown.catch(() => {});
    return step.shown;
  }

  /**
   * Sends a command that becomes a step of the journal (a page to the trash, a restore) in its
   * turn: after the steps and commands asked for before it, and after every operation the save
   * queues hold at this moment (chosen under the pen: at the lift, so after the stroke of that
   * contact). So the journal has the steps in the order the person acted,
   * and the undo that follows takes back the right one. Commands sent at the same time are not
   * ordered with each other, and a stroke that waits for another try is not in the journal yet.
   * The call is made with the pen up; what is written after it is sent after its answer.
   */
  inTurn<T>(call: () => Promise<T>): Promise<T> {
    return this.#inTurn(() => call());
  }

  /** {@link inTurn}; `saved` is false when the core refused an operation taken before the turn. */
  #inTurn<T>(call: (saved: boolean) => Promise<T>): Promise<T> {
    // The places are taken now, in every queue and among the window's own commands. Under the
    // pen the place in the queues is taken at the lift, in its microtasks: the stroke of this
    // contact becomes an operation only then (the engine hands it over before it says the pen
    // is up), and the person sees it as older than the press. Taken at the press, an undo ran
    // ahead of that stroke and took back the step before it; when that step had made the
    // course or the lecture, the stroke was refused and lost (review finding ui-save-1 of
    // 14 December 2026).
    const take = () => this.#queues.map((queue) => queue.turn());
    let turns = this.pen.down ? undefined : take();
    const before = this.#turns;
    const answer = (async () => {
      try {
        if (!turns) {
          await this.pen.up();
          turns = take();
        }
        await before;
        const saved = await Promise.all(turns.map((turn) => turn.ready));
        await this.pen.up();
        return await call(!saved.includes(false));
      } finally {
        // Whatever happened, the save queues go on.
        for (const turn of turns ?? []) turn.done();
      }
    })();
    this.#turns = answer.then(
      () => {},
      () => {},
    );
    return answer;
  }

  /** Shows what a step changed: where it happened, or on the screen it leads to. */
  async #showStep(answer: Promise<UndoResult | undefined>, before: Promise<void>): Promise<void> {
    const result = await answer;
    await before;
    if (!result?.applied) return;
    if (this.#undoHandler && (await this.#undoHandler(result))) return;
    const at = result.location;
    if (!at) return;
    await this.pen.up();
    if (at.at === 'library') router.go({ name: 'library' });
    else if (at.at === 'course') router.go({ name: 'course', course: at.course });
    else {
      this.pendingReveal = pageTarget(result);
      router.go({ name: 'editor', course: at.course, section: at.section, page: at.page });
    }
  }

  /**
   * Puts the window's journal commands behind a save queue (the editor's, for its ink). The
   * returned function takes the queue out again; the editor calls it once the queue is empty,
   * which can be after it closed.
   */
  behindSaves(queue: SaveQueue): () => void {
    this.#queues = [...this.#queues, queue];
    return () => {
      this.#queues = this.#queues.filter((other) => other !== queue);
    };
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
    this.#whenUp(() => (this.undo = undo));
  }

  /**
   * Runs `write` at once while the pen is up and nothing waits, else at the lift, after the
   * writes that came before it.
   */
  #whenUp(write: () => void): void {
    if (!this.pen.down && this.#held.length === 0) {
      write();
      return;
    }
    this.#held.push(write);
    if (this.#held.length === 1) void this.pen.up().then(() => this.#release());
  }

  #release(): void {
    if (this.pen.down) {
      // Down again before the turn came: the next lift.
      void this.pen.up().then(() => this.#release());
      return;
    }
    const held = this.#held;
    this.#held = [];
    for (const write of held) {
      try {
        write();
      } catch {
        // One write that fails does not keep back the ones behind it.
      }
    }
  }

  /** {@link #whenUp}, as a promise that resolves after the write ran (and rejects if it threw). */
  #written(write: () => void): Promise<void> {
    return new Promise((resolve, reject) => {
      this.#whenUp(() => {
        try {
          write();
          resolve();
        } catch (error) {
          reject(error instanceof Error ? error : new Error(String(error)));
        }
      });
    });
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
    this.#stored = prefs;
    this.#showPrefs();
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
    if (fromChange && resolveLanguage(prefs.language) !== this.#locale) void this.#reloadSaved();
  }

  /**
   * Resolves once the save queues hold nothing and the pen is up, however long the tries take:
   * the queue of the open editor and those of editors that closed and still save. A stroke that
   * waits for another try lives only in its queue, so the page must not go before (a reload, the
   * window closing). False when the core refused one of these changes for good.
   */
  async saved(): Promise<boolean> {
    let all = true;
    for (;;) {
      await this.pen.up();
      const waiting = this.#queues.filter((queue) => queue.open > 0);
      if (waiting.length === 0) return all;
      const turns = waiting.map((queue) => queue.turn());
      for (const turn of turns) turn.done();
      const ready = await Promise.all(turns.map((turn) => turn.ready));
      if (ready.includes(false)) all = false;
    }
  }

  /**
   * The window is to close: the stroke under the pen ends, and everything that is not saved is
   * tried now ({@link InkSaver.hurry}). Answers how many changes the core does not have yet;
   * {@link saved} tells when it has them.
   */
  hurrySaves(): number {
    for (const queue of this.#queues) queue.hurry();
    return this.#queues.reduce((open, queue) => open + queue.open, 0);
  }

  /**
   * Reloads for a new language once every stroke is saved (bug hunt finding states-1 of
   * 14 December 2026). While saving fails the window keeps its language.
   */
  async #reloadSaved(): Promise<void> {
    await this.saved();
    const language = this.#stored?.language;
    if (language && resolveLanguage(language) !== this.#locale) location.reload();
  }
}

export const app = new AppState();
