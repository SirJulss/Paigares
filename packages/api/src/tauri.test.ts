import { beforeEach, describe, expect, it, vi } from 'vitest';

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

const { TauriBackend } = await import('./tauri');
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
});
