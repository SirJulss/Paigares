import { describe, expect, it } from 'vitest';
import { MOCK_SCENARIOS } from '@paigares/api/mock';
import { createBackend, mockOptions } from './connect';

describe('mockOptions', () => {
  it('reads the kind and the latency from the URL', () => {
    expect(mockOptions('')).toEqual({ kind: 'empty', latencyMs: 0 });
    expect(mockOptions('?mock=demo&latency=1500')).toEqual({ kind: 'demo', latencyMs: 1500 });
    expect(mockOptions('?mock=fail')).toEqual({ kind: 'fail', latencyMs: 0 });
    expect(mockOptions('?mock=something&latency=-5')).toEqual({ kind: 'empty', latencyMs: 0 });
    expect(mockOptions('?latency=99999').latencyMs).toBe(10_000);
  });

  it('takes every scenario of the Test 3 screens as the demo in that state', () => {
    for (const scenario of MOCK_SCENARIOS) {
      expect(mockOptions(`?mock=${scenario}`)).toEqual({ kind: 'demo', latencyMs: 0, scenario });
    }
    expect(mockOptions('?mock=export&latency=1500')).toEqual({
      kind: 'demo',
      latencyMs: 1500,
      scenario: 'export',
    });
  });
});

describe('createBackend in a browser', () => {
  it('hands the scenario to the demo backend', async () => {
    const api = await createBackend('de', '?mock=no-reader');
    expect(await api.call('reader.status', {})).toEqual({ state: 'off' });
    const { courses } = await api.call('library.list', {});
    expect(courses.length).toBe(7);
    const plain = await createBackend('de', '?mock=demo');
    expect(await plain.call('reader.status', {})).toMatchObject({ state: 'ready' });
  });

  it('takes the home server scenario next to the data, and nothing it does not know', () => {
    expect(mockOptions('?mock=demo&server=ok')).toEqual({
      kind: 'demo',
      latencyMs: 0,
      server: 'ok',
    });
    expect(mockOptions('?server=codewrong').server).toBe('codewrong');
    expect(mockOptions('?mock=demo&server=none')).toEqual({ kind: 'demo', latencyMs: 0 });
    expect(mockOptions('?mock=demo&server=elsewhere').server).toBeUndefined();
  });
});
