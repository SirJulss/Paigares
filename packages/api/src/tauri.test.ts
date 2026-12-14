import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ApiError, ApiEvent, Topic } from './model';

const calls: { cmd: string; args: unknown }[] = [];
let answer: unknown = null;

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async (cmd: string, args: unknown) => {
    calls.push({ cmd, args });
    if (answer instanceof Error) throw answer;
    return answer;
  }),
  Channel: class {
    onmessage: (m: unknown) => void;
    constructor(onmessage: (m: unknown) => void) {
      this.onmessage = onmessage;
    }
  },
}));

const { TauriBackend, tauriCore } = await import('./tauri');
const { BackendError } = await import('./backend');
const { decodeCallFrame, encodeInkBatch } = await import('./wire');

const page = '01KCB0JR00041061050R3GG28A';
const session = '01KCB0JR0000000000000000SR';

beforeEach(() => {
  calls.length = 0;
  answer = null;
});

describe('TauriBackend', () => {
  it('sends JSON operations through `call`', async () => {
    answer = { courses: [] };
    const api = new TauriBackend();
    expect(await api.call('library.list', {})).toEqual({ courses: [] });
    expect(calls).toEqual([{ cmd: 'call', args: { name: 'library.list', args: {} } }]);
  });

  it('sends binary operations as a raw call frame', async () => {
    const api = new TauriBackend();
    const payload = encodeInkBatch({ page, rev: 0, records: [] });
    answer = { undo: { can_undo: true, can_redo: false }, pages: [] };
    await api.call('ink.add', { session, page, payload });
    const sent = calls[0];
    expect(sent?.cmd).toBe('call_bin');
    const frame = decodeCallFrame(sent?.args as Uint8Array);
    expect(frame.name).toBe('ink.add');
    expect(JSON.parse(frame.args)).toEqual({ session, page });
    expect(frame.payload).toEqual(payload);

    answer = payload.buffer;
    const bytes = await api.call('ink.page', { page });
    expect(bytes).toBeInstanceOf(Uint8Array);
    expect(bytes).toEqual(payload);
  });

  it('sends whole-stroke erase with an empty batch and no parents', async () => {
    const api = new TauriBackend();
    const payload = encodeInkBatch({ page, rev: 0, records: [] });
    answer = { undo: { can_undo: true, can_redo: false }, pages: [], in_trash: false };
    const r = await api.call('ink.erase', { session, page, remove: [], parents: [], payload });
    expect(r.in_trash).toBe(false);
    const frame = decodeCallFrame(calls[0]?.args as Uint8Array);
    expect(JSON.parse(frame.args)).toEqual({ session, page, remove: [], parents: [] });
    expect(frame.payload.length).toBe(36);
  });

  it('turns rejections into BackendError', async () => {
    answer = Object.assign(new Error('x'), {});
    const api = new TauriBackend();
    await expect(api.call('prefs.get', {})).rejects.toBeInstanceOf(BackendError);
  });

  it('subscribes with a channel and unsubscribes by id', async () => {
    answer = 7;
    const api = new TauriBackend();
    const off = api.events([{ topic: 'library' }], () => undefined);
    await Promise.resolve();
    expect(calls[0]?.cmd).toBe('subscribe');
    off();
    off();
    await new Promise((r) => setTimeout(r, 0));
    expect(calls.filter((c) => c.cmd === 'unsubscribe')).toEqual([
      { cmd: 'unsubscribe', args: { id: 7 } },
    ]);
  });

  it('hands every event of the channel to the listener until it unsubscribes', async () => {
    answer = 3;
    const api = new TauriBackend();
    const seen: ApiEvent[] = [];
    const topics: Topic[] = [{ topic: 'status' }, { topic: 'session', session }];
    const off = api.events(topics, (event) => seen.push(event));
    const sent = calls[0]?.args as { topics: Topic[]; events: { onmessage(m: unknown): void } };
    expect(sent.topics).toEqual(topics);
    // What the shell sends over the channel: the events of docs/api/test1.md §7 as JSON.
    const error: ApiError = {
      code: 'storage_full',
      msg_key: 'error.storage_full',
      retryable: true,
    };
    const events: ApiEvent[] = [
      { type: 'save_failed', error },
      { type: 'saved' },
      { type: 'undo_changed', session, undo: { can_undo: true, can_redo: false } },
    ];
    for (const event of events) sent.events.onmessage(event);
    expect(seen).toEqual(events);
    off();
    sent.events.onmessage({ type: 'saved' });
    expect(seen).toHaveLength(3);
  });

  it('exposes invoke and Channel for the pen helper bridge', async () => {
    answer = { enabled: true };
    expect(await tauriCore.invoke('plugin:paigares-pen|status')).toEqual({ enabled: true });
    expect(calls).toEqual([{ cmd: 'plugin:paigares-pen|status', args: undefined }]);
    const got: unknown[] = [];
    const channel = new tauriCore.Channel<unknown>((m) => got.push(m));
    channel.onmessage('batch');
    expect(got).toEqual(['batch']);
  });
});
