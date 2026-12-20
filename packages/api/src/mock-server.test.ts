import { describe, expect, it } from 'vitest';

import { BackendError } from './backend';
import { MockBackend } from './mock';
import { parseCode } from './mock-server';
import type { ApiEvent } from './model';

async function key(call: Promise<unknown>): Promise<string> {
  try {
    await call;
  } catch (e) {
    return BackendError.from(e).msgKey;
  }
  return 'no error';
}

describe('the mock home server', () => {
  it('pairs: a link fills the form, the connect changes the status and says so', async () => {
    const mock = new MockBackend();
    const events: ApiEvent[] = [];
    mock.events([{ topic: 'server' }], (e) => events.push(e));
    expect(await mock.call('server.status', {})).toEqual({ state: 'none' });

    const pasted = await mock.call('server.check', {
      address: 'paigares://pair?s=http%3A%2F%2F127.0.0.1%3A8795&c=K7QM-4XPA',
    });
    expect(pasted).toMatchObject({
      name: 'Heimserver',
      address: 'http://127.0.0.1:8795',
      host: '127.0.0.1:8795',
      code: 'K7QM-4XPA',
      courses: 0,
    });
    expect(await mock.call('server.status', {})).toEqual({ state: 'none' });

    const status = await mock.call('server.connect', {
      address: pasted.address,
      code: 'k7qm 4xpa',
    });
    expect(status.state).toBe('connected');
    await Promise.resolve();
    expect(events).toEqual([{ type: 'server_changed', status }]);
    const { devices } = await mock.call('server.devices', {});
    expect(devices.map((d) => d.this)).toEqual([true]);
  });

  it('refuses what the core refuses before any request', async () => {
    const mock = new MockBackend();
    const check = (address: string) => key(mock.call('server.check', { address }));
    expect(await check('')).toBe('error.pair_address');
    expect(await check('http://127.0.0.1:8795/api')).toBe('error.pair_address');
    expect(await check('http://192.168.1.5:8795')).toBe('error.pair_https');
    expect(await check('heim.example')).toBe('error.pair_certificate');
    expect(await check('127.0.0.1:8795')).toBe('no error');
    expect(
      await key(mock.call('server.connect', { address: 'http://127.0.0.1:1', code: 'K7QM-4XP0' })),
    ).toBe('error.pair_code_malformed');
    expect(parseCode('k7qm-4xpa-k7qm-4xpa')).toBe('K7QM4XPAK7QM4XPA');
    expect(parseCode('K7QM-4XPAB')).toBeNull();
  });

  it('answers each scenario its own way and changes nothing', async () => {
    const connect = { address: 'http://127.0.0.1:8795', code: 'K7QM-4XPA' };
    for (const [server, expected] of [
      ['codewrong', 'error.pair_code_invalid'],
      ['codeexpired', 'error.pair_code_expired'],
      ['codeused', 'error.pair_code_used'],
      ['ratelimit', 'error.pair_rate_limited'],
      ['unreachable', 'error.pair_failed'],
    ] as const) {
      const mock = new MockBackend({ server });
      expect(await key(mock.call('server.connect', connect))).toBe(expected);
      expect(await mock.call('server.status', {})).toEqual({ state: 'none' });
    }
    expect(
      await key(new MockBackend({ server: 'unreachable' }).call('server.check', connect)),
    ).toBe('error.pair_unreachable');
    const offline = new MockBackend({ server: 'offline' });
    expect(await key(offline.call('server.pair_code', {}))).toBe('error.pair_show_offline');
    expect(await key(offline.call('server.devices', {}))).toBe('error.devices_offline');
    expect(await key(new MockBackend().call('server.pair_code', {}))).toBe('error.server_none');
  });

  it('shows a code with its link and removes devices, this one included', async () => {
    const now = 1_800_000_000_000;
    const mock = new MockBackend({ server: 'ok', now: () => now });
    const shown = await mock.call('server.pair_code', {});
    expect(shown.expires).toBe(now + 600_000);
    expect(shown.link).toBe(
      `paigares://pair?s=${encodeURIComponent(shown.address)}&c=${shown.code}`,
    );
    expect((await mock.call('server.pair_code', {})).code).not.toBe(shown.code);

    const { devices } = await mock.call('server.devices', {});
    expect(devices).toHaveLength(3);
    const other = devices.find((d) => !d.this);
    const me = devices.find((d) => d.this);
    if (!other || !me) throw new Error('the mock lists this device and others');
    const left = await mock.call('server.revoke_device', { device: other.id });
    expect(left.devices.map((d) => d.id)).not.toContain(other.id);
    expect(left.devices).toHaveLength(2);

    expect((await mock.call('server.revoke_device', { device: me.id })).devices).toEqual([]);
    expect(await mock.call('server.status', {})).toEqual({ state: 'none' });
  });
});
