// The window state against the in-memory core: what reaches the backend is plain data (a pen
// edited in Einstellungen used to arrive as reactive state, and the MockBackend's clone failed
// with a DataCloneError), and the screens can mount before the session is open. And the two
// rules of the pen path the window state keeps: what the core says during a stroke becomes state
// at the lift, and an undo acts on the stroke the person sees as last, also while that stroke
// is still on its way to the core.

import {
  BackendError,
  decodeInkBatch,
  encodeInkBatch,
  type ApiEvent,
  type Backend,
  type OpName,
  type Pen,
  type Req,
  type Res,
  type Topic,
} from '@paigares/api';
import { encodeSyntheticStroke, MockBackend } from '@paigares/api/mock';
import type { InkOp, TauriCore } from '@paigares/ink';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AppState, plainData, SessionGate } from './app.svelte';
import { InkSaver } from './ink-saver';
import { appEnv, penHelper } from './pen-source';
import { THEME_STORAGE_KEY, type ThemeIndex } from './theme';

const THEMES: ThemeIndex = {
  defaults: { light: 'paigares-light', dark: 'paigares-dark' },
  variants: [],
};

/** Lets every promise that is ready run, and the mock's events arrive. */
const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

/** What local storage holds, so a test sees when the theme cache is written. */
function stubStorage(): Map<string, string> {
  const items = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => items.get(key) ?? null,
    setItem: (key: string, value: string) => void items.set(key, value),
    removeItem: (key: string) => void items.delete(key),
  });
  return items;
}

/**
 * The in-memory core behind a door the test holds: the answers of the named operations wait
 * until the test lets them through, and the first calls of an operation can be made to fail
 * with an error the UI may retry.
 */
class Staged implements Backend {
  readonly inner = new MockBackend();
  /** The operations that reached the core, in the order they were called. */
  readonly calls: string[] = [];
  readonly #held = new Map<string, (() => void)[]>();
  readonly #failing = new Map<string, number>();
  readonly #refused = new Set<string>();

  /** Holds the answers of `name` from now on. */
  hold(name: OpName) {
    this.#held.set(name, []);
  }

  /** Lets the held answers of `name` through, and the ones that follow. */
  release(name: OpName) {
    const waiting = this.#held.get(name) ?? [];
    this.#held.delete(name);
    for (const go of waiting) go();
  }

  /** The next `times` calls of `name` fail and may be retried. */
  fail(name: OpName, times: number) {
    this.#failing.set(name, times);
  }

  /** Refuses `name` for good from now on. */
  refuse(name: OpName) {
    this.#refused.add(name);
  }

  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    this.calls.push(name);
    if (this.#refused.has(name)) throw new Error('refused');
    const failing = this.#failing.get(name) ?? 0;
    if (failing > 0) {
      this.#failing.set(name, failing - 1);
      throw new BackendError({
        code: 'internal',
        msg_key: 'error.internal',
        params: {},
        retryable: true,
      });
    }
    // A slow disk: the core does the work when the door opens, and answers then.
    const held = this.#held.get(name);
    if (held) await new Promise<void>((resolve) => held.push(resolve));
    return this.inner.call(name, args);
  }

  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    return this.inner.events(topics, onEvent);
  }
}

/** A window on a course with one page, and the editor's save queue for its ink. */
async function lecture(core: Staged) {
  const app = new AppState();
  await app.start(core, 'en', THEMES);
  const created = await core.inner.call('course.create', {
    session: app.session,
    id: app.ids.next(),
    section: app.ids.next(),
    title: 'Analysis',
  });
  const page = created.page;
  const failing: boolean[] = [];
  const refused: string[] = [];
  const waits: (() => void)[] = [];
  // What the editor's `send` does for a stroke, without the screen.
  const saver = new InkSaver(app.pen, {
    send: async (op) => {
      if (op.type !== 'add') throw new Error('only strokes here');
      const applied = await app.core.call('ink.add', {
        session: app.session,
        page: op.page,
        payload: encodeInkBatch({ page: op.page, rev: 0, records: op.records }),
      });
      return () => app.noteUndo(applied.undo);
    },
    retryable: (error) => error instanceof BackendError && error.retryable,
    failing: (now) => void failing.push(now),
    refused: (op) => void refused.push(op.type),
    wait: () => new Promise((resolve) => waits.push(resolve)),
  });
  app.behindSaves(saver);
  // The editor shows the steps of its own lecture itself; nothing navigates.
  app.handleUndo(() => true);
  let y = 100;
  /** A stroke the person just finished: the engine's operation for it. */
  const write = (): { id: string; op: InkOp } => {
    const id = app.ids.next();
    y += 50;
    const stroke = encodeSyntheticStroke({
      tool: 'fountain',
      colour: 0,
      width: 240,
      t0: 1_765_584_000_000,
      dur: 100,
      points: [
        [10, y],
        [50, y + 5],
      ],
    });
    const op: InkOp = { type: 'add', page, records: [{ id, stroke }] };
    saver.enqueue(op);
    return { id, op };
  };
  /** The ids of the strokes the core has on the page. */
  const strokes = async () => {
    const bytes = await core.inner.call('ink.page', { page });
    return decodeIds(bytes);
  };
  return { app, page, saver, write, strokes, failing, refused, waits };
}

function decodeIds(bytes: Uint8Array): string[] {
  return decodeInkBatch(bytes)
    .records.map((record) => record.id)
    .sort();
}

beforeEach(() => {
  vi.stubGlobal('addEventListener', () => {});
  vi.stubGlobal('matchMedia', () => ({ matches: false }));
  vi.stubGlobal('document', { documentElement: { dataset: {} } });
  vi.stubGlobal('navigator', { languages: ['en-GB'], language: 'en-GB' });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('AppState', () => {
  it('sends a pen taken from reactive preferences as plain data', async () => {
    const app = new AppState();
    await app.start(new MockBackend(), 'en', THEMES);
    const prefs = app.prefs;
    if (!prefs) throw new Error('no prefs');
    // What the Stift's editor does: spread the reactive Stift and change its ink. Vitest runs
    // Svelte's server build, where $state makes no proxies, so a plain Proxy stands in for the
    // reactive Stift: structuredClone refuses both alike.
    const reactive = new Proxy(prefs.pen, {});
    await app.setPrefs({ pen: new Proxy({ ...reactive, ink: 'red' as const }, {}) });
    expect(app.prefs?.pen.ink).toBe('red');
  });
});

// Design round and code review of 23 December 2026: a refused `prefs.set` left the control on the
// refused choice, and Stiftart then Farbe lost the Stiftart while it was still being saved.
describe('changes of the preferences', () => {
  it('keeps the first of two quick changes', async () => {
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    core.hold('prefs.set');
    // What the Stift's editor does: each change starts from the Stift that is shown.
    const kind = app.setPrefs({ pen: { ...(app.prefs?.pen as Pen), kind: 'pencil' } });
    await tick();
    const ink = app.setPrefs({ pen: { ...(app.prefs?.pen as Pen), ink: 'red' } });
    await tick();
    expect(app.prefs?.pen).toMatchObject({ kind: 'pencil', ink: 'red' });
    core.release('prefs.set');
    await Promise.all([kind, ink]);
    expect(app.prefs?.pen).toMatchObject({ kind: 'pencil', ink: 'red' });
    expect((await core.call('prefs.get', {})).pen).toMatchObject({ kind: 'pencil', ink: 'red' });
  });

  it('shows the stored value again when the core refuses', async () => {
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    core.fail('prefs.set', 1);
    const set = app.setPrefs({ handedness: 'left' });
    await expect(set).rejects.toBeInstanceOf(BackendError);
    expect(app.prefs?.handedness).toBe('right');
    // The next change goes through and does not bring the refused one back.
    await app.setPrefs({ finger_mode: 'on' });
    expect(app.prefs?.handedness).toBe('right');
    expect(app.prefs?.finger_mode).toBe('on');
  });
});

// Bug hunt finding pen-2 of 14 December 2026 (#17): only a mounted editor told the plugin of the
// setting, and Einstellungen is a screen of its own. With "Aus" the native helper stayed on and
// kept the barrel buttons from the page.
describe('the setting Linux-Stifthelfer', () => {
  /** The plugin (crates/plugin-pen-gtk/src/lib.rs): on at the start of the app. */
  function plugin() {
    const native = { enabled: true, subscribed: false };
    const core: TauriCore = {
      invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
        const name = cmd.replace('plugin:paigares-pen|', '');
        if (name === 'set_enabled') native.enabled = args?.['enabled'] === true;
        if (name === 'subscribe') native.subscribed = true;
        if (name === 'unsubscribe') native.subscribed = false;
        if (name === 'now') return Promise.resolve(performance.now() as T);
        const status = { backend: 'wayland', tabletSeat: true, forcedOff: false };
        return Promise.resolve({ ...status, enabled: native.enabled } as T);
      },
      Channel: class {
        onmessage: (message: unknown) => void = () => undefined;
      },
    };
    vi.spyOn(appEnv, 'available').mockReturnValue(true);
    vi.spyOn(appEnv, 'core').mockResolvedValue(core);
    return native;
  }

  /** What an editor that mounts now does with the helper; ends with its unmount. */
  async function editor(app: AppState): Promise<() => void> {
    const view = new EventTarget();
    const doc = Object.assign(new EventTarget(), { defaultView: view, visibilityState: 'visible' });
    const host = Object.assign(new EventTarget(), { ownerDocument: doc });
    const source = await penHelper.source(app.prefs?.pen_helper ?? 'auto');
    const detach = source?.attach(host as unknown as HTMLElement, { batch: () => undefined });
    await tick();
    return () => detach?.();
  }

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('switches the native helper off in a session that starts with Aus, without an editor', async () => {
    const native = plugin();
    const core = new Staged();
    await core.inner.call('prefs.set', { pen_helper: 'off' });
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    await tick();
    expect(native.enabled).toBe(false);
  });

  it('follows a change made in Einstellungen, off and on again, and so does the next editor', async () => {
    const native = plugin();
    const app = new AppState();
    await app.start(new Staged(), 'en', THEMES);
    const close = await editor(app);
    expect(native).toEqual({ enabled: true, subscribed: true });
    close();

    await app.setPrefs({ pen_helper: 'off' });
    await tick();
    expect(native).toEqual({ enabled: false, subscribed: false });
    (await editor(app))();
    expect(native).toEqual({ enabled: false, subscribed: false });

    await app.setPrefs({ pen_helper: 'auto' });
    await tick();
    expect(native.enabled).toBe(true);
    const again = await editor(app);
    expect(native).toEqual({ enabled: true, subscribed: true });
    again();
  });

  it('follows the stored setting when the core refuses the change', async () => {
    const native = plugin();
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    core.fail('prefs.set', 1);
    await expect(app.setPrefs({ pen_helper: 'off' })).rejects.toBeInstanceOf(BackendError);
    await tick();
    expect(native.enabled).toBe(true);
  });
});

describe('AppState and the pen (CLAUDE.md §3: pen down means no state write)', () => {
  it('takes what the core announces during a stroke at the lift, in the order it came', async () => {
    const storage = stubStorage();
    const core = new MockBackend();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    const theme = () => document.documentElement.dataset['theme'];
    expect(app.undo).toEqual({ can_undo: false, can_redo: false });
    expect(app.prefs?.appearance).toBe('auto');
    expect(theme()).toBe('paigares-light');
    const cached = new Map(storage);

    // The pen goes down. Meanwhile the core finishes a command of this window (its
    // `undo_changed` arrives), Einstellungen in another window picks the dark appearance
    // (`prefs_changed`), and a second answer of this window's journal follows.
    app.pen.set(true);
    await core.call('course.create', {
      session: app.session,
      id: app.ids.next(),
      section: app.ids.next(),
      title: 'Analysis',
    });
    await core.call('prefs.set', { appearance: 'dark', handedness: 'left' });
    await core.call('edit.undo', { session: app.session });
    await tick();

    // Nothing of it is state yet, and nothing reached the document or the theme cache.
    expect(app.undo).toEqual({ can_undo: false, can_redo: false });
    expect(app.prefs?.appearance).toBe('auto');
    expect(app.prefs?.handedness).toBe('right');
    expect(theme()).toBe('paigares-light');
    expect(new Map(storage)).toEqual(cached);

    // The lift: everything applies before the next input, the latest news last.
    app.pen.set(false);
    await Promise.resolve();
    expect(app.undo).toEqual({ can_undo: false, can_redo: true });
    expect(app.prefs?.appearance).toBe('dark');
    expect(app.prefs?.handedness).toBe('left');
    expect(theme()).toBe('paigares-dark');
    expect(storage.get(THEME_STORAGE_KEY)).toContain('"appearance":"dark"');
  });

  it('keeps the order between events held back and an answer noted after them', async () => {
    const core = new MockBackend();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    app.pen.set(true);
    await core.call('course.create', {
      session: app.session,
      id: app.ids.next(),
      section: app.ids.next(),
      title: 'Analysis',
    });
    await tick();
    // An answer that is noted while the event before it still waits goes behind it.
    app.noteUndo({ can_undo: true, can_redo: true });
    expect(app.undo).toEqual({ can_undo: false, can_redo: false });
    app.pen.set(false);
    await Promise.resolve();
    expect(app.undo).toEqual({ can_undo: true, can_redo: true });
    // With the pen up and nothing waiting, state follows at once.
    app.noteUndo({ can_undo: false, can_redo: false });
    expect(app.undo).toEqual({ can_undo: false, can_redo: false });
  });

  it('holds the answer of setPrefs that arrives under the pen until the lift', async () => {
    const storage = stubStorage();
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    const theme = () => document.documentElement.dataset['theme'];
    core.hold('prefs.set');
    let done = false;
    const set = app.setPrefs({ appearance: 'dark' }).then(() => (done = true));
    await tick();
    const cached = new Map(storage);
    // The person writes on; the answer comes in the middle of the stroke.
    app.pen.set(true);
    const before = app.prefs;
    core.release('prefs.set');
    await tick();
    expect(app.prefs).toBe(before);
    expect(theme()).toBe('paigares-light');
    expect(new Map(storage)).toEqual(cached);
    expect(done).toBe(false);
    app.pen.set(false);
    await set;
    expect(app.prefs?.appearance).toBe('dark');
    expect(theme()).toBe('paigares-dark');
  });

  it('holds a refusal of setPrefs that arrives under the pen until the lift', async () => {
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    let refuse = () => {};
    const inner = core.call.bind(core);
    core.call = ((name: OpName, args: never) =>
      name === 'prefs.set'
        ? new Promise((_, reject) => (refuse = () => reject(new Error('disk'))))
        : inner(name, args)) as typeof core.call;
    let refused = false;
    const set = app.setPrefs({ handedness: 'left' }).catch(() => (refused = true));
    await tick();
    expect(app.prefs?.handedness).toBe('left');
    app.pen.set(true);
    refuse();
    await tick();
    expect(app.prefs?.handedness).toBe('left');
    expect(refused).toBe(false);
    app.pen.set(false);
    await set;
    expect(app.prefs?.handedness).toBe('right');
    expect(refused).toBe(true);
  });

  it('sends no preference to the core while the pen is down', async () => {
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    app.pen.set(true);
    const set = app.setPrefs({ pen_seen: true });
    await tick();
    expect(core.calls).not.toContain('prefs.set');
    app.pen.set(false);
    await set;
    expect(core.calls).toContain('prefs.set');
    expect(app.prefs?.pen_seen).toBe(true);
  });
});

describe('undo, redo and the save queue', () => {
  it('undoes the stroke that is still on its way, not the one before it', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    expect(await strokes()).toEqual([first.id]);

    // The disk is slow. The person writes a second stroke and undoes at once.
    core.hold('ink.add');
    write();
    await tick();
    const undone = app.step('undo');
    await tick();
    // The undo has not gone to the core: the stroke it is meant for is not a step there yet.
    expect(core.calls).not.toContain('edit.undo');
    core.release('ink.add');
    await undone;

    expect(await strokes()).toEqual([first.id]);
    expect(app.undo).toEqual({ can_undo: true, can_redo: true });
    expect(core.calls.slice(-2)).toEqual(['ink.add', 'edit.undo']);
  });

  it('waits while saving fails, then undoes the new stroke and nothing older', async () => {
    const core = new Staged();
    const { app, write, strokes, saver, failing, waits } = await lecture(core);
    const first = write();
    await saver.settled();

    // Saving fails. The person writes a stroke and undoes it.
    core.fail('ink.add', 2);
    write();
    await tick();
    const undone = app.step('undo');
    await tick();
    expect(failing).toEqual([true]);
    // Nothing older is undone while the stroke waits for its next try.
    expect(core.calls).not.toContain('edit.undo');
    expect(await strokes()).toEqual([first.id]);
    waits.shift()?.();
    await tick();
    expect(core.calls).not.toContain('edit.undo');
    expect(await strokes()).toEqual([first.id]);

    // The third try goes through: the stroke is saved, and the undo takes it back.
    waits.shift()?.();
    await undone;
    await saver.settled();
    expect(failing).toEqual([true, false]);
    expect(core.calls.slice(-2)).toEqual(['ink.add', 'edit.undo']);
    expect(await strokes()).toEqual([first.id]);
    // It was the new stroke that went: redo brings it back as the second one.
    await app.step('redo');
    expect(await strokes()).toHaveLength(2);
  });

  it('sends a stroke written after the undo only when the core has answered the undo', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    core.hold('edit.undo');
    const undone = app.step('undo');
    await tick();
    expect(core.calls.at(-1)).toBe('edit.undo');
    // The next stroke is finished while the undo is on its way.
    const second = write();
    await tick();
    expect(core.calls.at(-1)).toBe('edit.undo');
    core.release('edit.undo');
    await undone;
    await saver.settled();
    expect(core.calls.slice(-2)).toEqual(['edit.undo', 'ink.add']);
    expect(await strokes()).toEqual([second.id]);
    expect(first.id).not.toBe(second.id);
    // The new stroke ended the redo, as in the core's journal.
    expect(app.undo).toEqual({ can_undo: true, can_redo: false });
  });

  it('takes several presses while a stroke waits for its save as one undo', async () => {
    const core = new Staged();
    const { app, write, strokes, saver, failing, waits } = await lecture(core);
    const first = write();
    await saver.settled();

    // Saving fails. The person writes a stroke and undoes it. Nothing happens on the screen,
    // so they press again, and once more.
    core.fail('ink.add', 2);
    write();
    await tick();
    const presses = [app.step('undo')];
    await tick();
    presses.push(app.step('undo'));
    waits.shift()?.();
    await tick();
    presses.push(app.step('undo'));
    await tick();
    expect(failing).toEqual([true]);
    expect(core.calls).not.toContain('edit.undo');
    // They write on; this stroke comes after the undo.
    const third = write();

    // Saving works again: one undo for the one stroke they saw as last, then the new stroke.
    waits.shift()?.();
    await Promise.all(presses);
    await saver.settled();
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual(['edit.undo']);
    expect(core.calls.slice(-3)).toEqual(['ink.add', 'edit.undo', 'ink.add']);
    // The stroke from before is still there.
    expect(await strokes()).toEqual([first.id, third.id].sort());
  });

  it('takes a second press while the save is slow as the same undo', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    core.hold('ink.add');
    write();
    await tick();
    const presses = [app.step('undo')];
    await tick();
    presses.push(app.step('undo'));
    await tick();
    core.release('ink.add');
    await Promise.all(presses);
    await saver.settled();
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual(['edit.undo']);
    expect(await strokes()).toEqual([first.id]);
    // The next press is a new step again.
    await app.step('undo');
    expect(await strokes()).toEqual([]);
  });

  it('takes a press while the core has not answered the step as the same step', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    write();
    await saver.settled();
    // The core is slow with the undo itself: the screen has not changed, the person presses on.
    core.hold('edit.undo');
    const presses = [app.step('undo')];
    await tick();
    expect(core.calls.at(-1)).toBe('edit.undo');
    presses.push(app.step('undo'));
    await tick();
    presses.push(app.step('undo'));
    core.release('edit.undo');
    await Promise.all(presses);
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual(['edit.undo']);
    expect(await strokes()).toEqual([first.id]);
  });

  it('takes a press while the screen has not followed the step as the same step', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    write();
    await saver.settled();
    // The screen work of a step takes until the test lets it end.
    const follows: (() => void)[] = [];
    let shown = 0;
    app.handleUndo(async () => {
      await new Promise<void>((resolve) => follows.push(resolve));
      shown += 1;
      return true;
    });
    const follow = async () => {
      for (let i = 0; i < 4; i++) {
        follows.shift()?.();
        await tick();
      }
    };
    const presses = [app.step('undo')];
    await tick();
    // The core has answered; the stroke is still on the screen.
    expect(core.calls.at(-1)).toBe('edit.undo');
    presses.push(app.step('undo'));
    await tick();
    await follow();
    await Promise.all(presses);
    expect(shown).toBe(1);
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual(['edit.undo']);
    expect(await strokes()).toEqual([first.id]);
    // The screen has followed: now a press is the next step.
    const next = app.step('undo');
    await tick();
    await follow();
    await next;
    expect(await strokes()).toEqual([]);
  });

  it('takes a waiting undo back when Wiederholen is pressed, and neither runs', async () => {
    const core = new Staged();
    const { app, write, strokes, saver, waits } = await lecture(core);
    const first = write();
    await saver.settled();
    core.fail('ink.add', 1);
    const second = write();
    await tick();
    // Rückgängig, then Wiederholen: the person wants the stroke after all.
    const steps = [app.step('undo')];
    await tick();
    steps.push(app.step('redo'));
    await tick();
    // They write on. Without the redo the undo would take the second stroke for good now.
    const third = write();
    waits.shift()?.();
    await Promise.all(steps);
    await saver.settled();
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual([]);
    expect(await strokes()).toEqual([first.id, second.id, third.id].sort());
    // Later steps work as ever.
    await app.step('undo');
    expect(await strokes()).toEqual([first.id, second.id].sort());
  });

  it('starts a new step for a press after a waiting one was taken back', async () => {
    const core = new Staged();
    const { app, write, strokes, saver, waits } = await lecture(core);
    const first = write();
    await saver.settled();
    core.fail('ink.add', 1);
    write();
    await tick();
    // Rückgängig, Wiederholen, Rückgängig: in the end the stroke is to go.
    const steps = [app.step('undo')];
    await tick();
    steps.push(app.step('redo'));
    await tick();
    steps.push(app.step('undo'));
    await tick();
    waits.shift()?.();
    await Promise.all(steps);
    await saver.settled();
    expect(core.calls.filter((c) => c.startsWith('edit.'))).toEqual(['edit.undo']);
    expect(await strokes()).toEqual([first.id]);
  });

  it('runs a redo pressed while the undo is at the core after it, in order', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    core.hold('edit.undo');
    const steps = [app.step('undo')];
    await tick();
    expect(core.calls.at(-1)).toBe('edit.undo');
    // The undo cannot be taken back any more: the redo follows it.
    steps.push(app.step('redo'));
    await tick();
    expect(core.calls.at(-1)).toBe('edit.undo');
    core.release('edit.undo');
    await Promise.all(steps);
    expect(core.calls.slice(-2)).toEqual(['edit.undo', 'edit.redo']);
    expect(await strokes()).toEqual([first.id]);
    expect(app.undo).toEqual({ can_undo: true, can_redo: false });
  });

  it('never calls the core for a step while the pen is down', async () => {
    const core = new Staged();
    const { app, write, saver } = await lecture(core);
    write();
    await saver.settled();
    // A finger tap while the pen rests on the page.
    app.pen.set(true);
    const undone = app.step('undo');
    await tick();
    expect(core.calls).not.toContain('edit.undo');
    app.pen.set(false);
    await undone;
    expect(core.calls.at(-1)).toBe('edit.undo');
    // Creating the course is the step that is left.
    expect(app.undo).toEqual({ can_undo: true, can_redo: true });
  });

  // Review finding ui-save-1 of 14 December 2026: a step pressed under the pen took its place
  // at the press, before the stroke of that contact was an operation, and so ran ahead of it.
  it('puts a step pressed under the pen behind the stroke of that contact, never before it', async () => {
    const core = new Staged();
    const { app, write, strokes, saver, refused } = await lecture(core);
    // Creating the course is the only step of the journal. Pen down, Rückgängig with the other
    // hand, lift: the engine hands the stroke over and then says the pen is up.
    app.pen.set(true);
    const undone = app.step('undo');
    await tick();
    const stroke = write();
    app.pen.set(false);
    await undone;
    await saver.settled();
    // The undo took the stroke back, not the course under it: nothing was refused and lost.
    expect(refused).toEqual([]);
    expect(core.calls.filter((c) => c === 'ink.add' || c === 'edit.undo')).toEqual([
      'ink.add',
      'edit.undo',
    ]);
    expect((await core.inner.call('library.list', {})).courses).toHaveLength(1);
    expect(await strokes()).toEqual([]);
    await app.step('redo');
    expect(await strokes()).toEqual([stroke.id]);
  });

  it('takes back the stroke being written under the pen, not the stroke before it', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    app.pen.set(true);
    const undone = app.step('undo');
    await tick();
    write();
    app.pen.set(false);
    await undone;
    await saver.settled();
    expect(await strokes()).toEqual([first.id]);
    expect(app.undo).toEqual({ can_undo: true, can_redo: true });
  });

  it('puts a journal command chosen under the pen behind the stroke of that contact', async () => {
    const core = new Staged();
    const { app, page, write, strokes, saver } = await lecture(core);
    app.pen.set(true);
    const trashed = app.inTurn(() => app.core.call('page.trash', { session: app.session, page }));
    await tick();
    const stroke = write();
    app.pen.set(false);
    await trashed;
    await saver.settled();
    expect(core.calls.filter((c) => c === 'ink.add' || c === 'page.trash')).toEqual([
      'ink.add',
      'page.trash',
    ]);
    // The undo that follows brings the page back, with the stroke on it.
    await app.step('undo');
    expect((await core.inner.call('trash.list', {})).items).toHaveLength(0);
    expect(await strokes()).toEqual([stroke.id]);
  });

  it('drops a step behind a stroke the core refused, and the queue goes on', async () => {
    const core = new Staged();
    const { app, page, write, strokes, saver, refused } = await lecture(core);
    const first = write();
    await saver.settled();
    // The second stroke reuses the id of the first with other bytes: the core refuses it.
    core.hold('ink.add');
    const stroke = encodeSyntheticStroke({
      tool: 'fountain',
      colour: 0,
      width: 240,
      t0: 1_765_584_000_000,
      dur: 100,
      points: [
        [10, 900],
        [50, 905],
      ],
    });
    saver.enqueue({ type: 'add', page, records: [{ id: first.id, stroke }] });
    await tick();
    const undone = app.step('undo');
    core.release('ink.add');
    await undone;
    expect(refused).toEqual(['add']);
    // The refusal took the stroke back; the undo must not take the first one as well.
    expect(core.calls).not.toContain('edit.undo');
    expect(await strokes()).toEqual([first.id]);
    // The next stroke and the next undo work as ever.
    const third = write();
    await app.step('undo');
    expect(core.calls.slice(-2)).toEqual(['ink.add', 'edit.undo']);
    expect(await strokes()).toEqual([first.id]);
    expect(third.id).not.toBe(first.id);
  });

  it('lets the save queue go on when the core fails to answer a step', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    const first = write();
    await saver.settled();
    core.fail('edit.undo', 1);
    await expect(app.step('undo')).rejects.toBeInstanceOf(BackendError);
    const second = write();
    await saver.settled();
    expect(await strokes()).toEqual([first.id, second.id].sort());
    // And the next step runs.
    await app.step('undo');
    expect(await strokes()).toEqual([first.id]);
  });

  it('sends a journal command in its turn, so the undo after it takes that command back', async () => {
    const core = new Staged();
    const { app, page, write, strokes, saver, waits } = await lecture(core);
    write();
    await saver.settled();
    // Saving fails once. The person writes a stroke and puts the page into the trash.
    core.fail('ink.add', 1);
    write();
    await tick();
    const trashed = app.inTurn(() => app.core.call('page.trash', { session: app.session, page }));
    await tick();
    // The stroke is not saved yet: the page waits, or the journal would have them swapped.
    expect(core.calls).not.toContain('page.trash');
    waits.shift()?.();
    await trashed;
    expect(core.calls.slice(-2)).toEqual(['ink.add', 'page.trash']);
    expect((await core.inner.call('trash.list', {})).items).toHaveLength(1);

    // Rückgängig brings the page back, with both strokes on it.
    await app.step('undo');
    expect((await core.inner.call('trash.list', {})).items).toHaveLength(0);
    expect(await strokes()).toHaveLength(2);
    // A stroke written after a command goes to the core after the command's answer.
    core.hold('page.trash');
    const again = app.inTurn(() => app.core.call('page.trash', { session: app.session, page }));
    await tick();
    write();
    await tick();
    expect(core.calls.at(-1)).toBe('page.trash');
    core.release('page.trash');
    await again;
    await saver.settled();
    expect(core.calls.slice(-2)).toEqual(['page.trash', 'ink.add']);
  });

  it('passes the failure of a command in its turn on, and the queue goes on', async () => {
    const core = new Staged();
    const { app, write, strokes, saver } = await lecture(core);
    await expect(app.inTurn(() => Promise.reject(new Error('refused')))).rejects.toThrow('refused');
    const first = write();
    await saver.settled();
    expect(await strokes()).toEqual([first.id]);
  });

  it('waits for the strokes of an editor that has closed, until its queue has left', async () => {
    const core = new Staged();
    const app = new AppState();
    await app.start(core, 'en', THEMES);
    // Outside the editor nothing waits.
    await app.step('undo');
    expect(core.calls.at(-1)).toBe('edit.undo');

    let ready: (saved: boolean) => void = () => {};
    let done = 0;
    const leave = app.behindSaves({
      open: 0,
      turn: () => ({
        ready: new Promise<boolean>((resolve) => (ready = resolve)),
        done: () => void (done += 1),
      }),
      hurry: () => {},
    });
    const before = core.calls.length;
    const step = app.step('undo');
    await tick();
    expect(core.calls).toHaveLength(before);
    ready(true);
    await step;
    expect(core.calls).toHaveLength(before + 1);
    expect(done).toBe(1);
    leave();
    await app.step('redo');
    expect(done).toBe(1);
  });

  it('shows the steps on screen in the order they were asked for', async () => {
    const core = new Staged();
    const { app, write, saver } = await lecture(core);
    write();
    await saver.settled();
    const seen: string[] = [];
    let slow: (() => void) | undefined;
    app.handleUndo(async (result) => {
      const what = result.ink[0]?.removed.length ? 'removed' : 'restored';
      // The first step's screen work takes longer than the second's.
      if (seen.length === 0 && !slow) await new Promise<void>((resolve) => (slow = resolve));
      seen.push(what);
      return true;
    });
    const steps = [app.step('undo')];
    await tick();
    // The undo is answered and its screen work runs. A redo pressed now is a step of its own.
    steps.push(app.step('redo'));
    await tick();
    // Both are answered by the core; the second waits for the first on screen.
    expect(core.calls.slice(-2)).toEqual(['edit.undo', 'edit.redo']);
    expect(seen).toEqual([]);
    slow?.();
    await Promise.all(steps);
    expect(seen).toEqual(['removed', 'restored']);
  });
});

/** Records what reaches the core. */
class Recorder implements Backend {
  calls: { name: string; args: unknown }[] = [];
  call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    this.calls.push({ name, args });
    return Promise.resolve(null as Res<K>);
  }
  events(_topics: Topic[], _onEvent: (event: ApiEvent) => void): () => void {
    return () => {};
  }
}

describe('a language switch and the save queue', () => {
  // Weekly bug hunt, states and language, 14 December 2026, states-1: a new language reloads
  // the page, and a stroke waiting for another try lives only in the save queue.
  it('reloads for a new language only once the strokes waiting for their save are saved', async () => {
    const reload = vi.fn();
    vi.stubGlobal('location', { reload, hash: '' });
    stubStorage();
    const core = new Staged();
    const { app, write, strokes, waits } = await lecture(core);

    core.fail('ink.add', 2);
    const stroke = write();
    await tick();
    await app.setPrefs({ language: 'de' });
    await tick();
    expect(reload).not.toHaveBeenCalled();
    waits.shift()?.();
    await tick();
    expect(reload).not.toHaveBeenCalled();

    // The next try goes through: the stroke is in the core, then the page reloads.
    waits.shift()?.();
    await tick();
    await tick();
    expect(await strokes()).toEqual([stroke.id]);
    expect(reload).toHaveBeenCalled();
  });

  it('reloads at once when nothing waits for its save', async () => {
    const reload = vi.fn();
    vi.stubGlobal('location', { reload, hash: '' });
    stubStorage();
    const core = new Staged();
    const { app } = await lecture(core);
    await app.setPrefs({ language: 'de' });
    await tick();
    expect(reload).toHaveBeenCalled();
  });
});

describe('closing the window and the save queue', () => {
  // #19; closing.svelte.test.ts has the waiting itself, on a queue without the core.
  it('tries what waits now, and tells whether the core has all of it', async () => {
    const core = new Staged();
    const { app, write, strokes } = await lecture(core);
    core.fail('ink.add', 1);
    const first = write();
    const second = write();
    await tick();
    expect(await strokes()).toEqual([]);

    // The pause of the first stroke is not over, and nobody ends it.
    expect(app.hurrySaves()).toBe(2);
    expect(await app.saved()).toBe(true);
    expect(await strokes()).toEqual([first.id, second.id].sort());
    expect(app.hurrySaves()).toBe(0);

    // A refused stroke waits no longer, but the core does not have it.
    core.refuse('ink.add');
    write();
    expect(await app.saved()).toBe(false);
    expect(app.hurrySaves()).toBe(0);
  });
});

describe('SessionGate', () => {
  it('holds a call that names the session until the session is open, then fills it in', async () => {
    const inner = new Recorder();
    let open: (id: string) => void = () => {};
    const gate = new SessionGate(inner, new Promise((resolve) => (open = resolve)));
    const pending = gate.call('trash.empty', { session: '' });
    // A query needs no session and goes at once.
    await gate.call('library.list', {});
    expect(inner.calls.map((c) => c.name)).toEqual(['library.list']);
    open('S1');
    await pending;
    expect(inner.calls[1]).toEqual({ name: 'trash.empty', args: { session: 'S1' } });
  });

  it('passes ink bytes through without copying them', async () => {
    const inner = new Recorder();
    const gate = new SessionGate(inner, Promise.resolve('S1'));
    const payload = new Uint8Array([1, 2, 3]);
    await gate.call('ink.add', { session: 'S1', page: 'P', payload } as never);
    expect((inner.calls[0]?.args as { payload: Uint8Array }).payload).toBe(payload);
  });
});

describe('plainData', () => {
  it('rebuilds proxies as plain objects and arrays', () => {
    const value = new Proxy({ pens: new Proxy([{ tool: 'pencil' }], {}) }, {});
    const copy = plainData(value);
    expect(copy).toEqual({ pens: [{ tool: 'pencil' }] });
    expect(() => structuredClone(copy)).not.toThrow();
  });
});
