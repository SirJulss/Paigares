// The window state against the in-memory core: what reaches the backend is plain data (a pen
// edited in Einstellungen used to arrive as reactive state, and the MockBackend's clone failed
// with a DataCloneError), and the screens can mount before the session is open.

import type { ApiEvent, Backend, OpName, Req, Res, Topic } from '@paigares/api';
import { MockBackend } from '@paigares/api/mock';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AppState, plainData, SessionGate } from './app.svelte';
import type { ThemeIndex } from './theme';

const THEMES: ThemeIndex = {
  defaults: { light: 'paigares-light', dark: 'paigares-dark' },
  variants: [],
};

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
    // What Einstellungen does: copy the reactive list and replace one pen. Vitest runs Svelte's
    // server build, where $state makes no proxies, so a plain Proxy stands in for the reactive
    // pens: structuredClone refuses both alike.
    const reactive = prefs.pens.map((pen) => new Proxy(pen, {}));
    const pens = [...reactive] as typeof prefs.pens;
    pens[1] = { tool: 'fountain', colour: { ink: 'red' }, width: 240 };
    await app.setPrefs({ pens });
    expect(app.prefs?.pens[1]?.colour).toEqual({ ink: 'red' });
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
