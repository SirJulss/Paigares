import { BackendError } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { formatSynced, isCode, isPairLink, pairFailure, spokenCode } from './server';

const failed = (msg_key: string, params: Record<string, number> = {}) =>
  new BackendError({ code: 'bad_request', msg_key, params, retryable: false });

describe('pairing codes and links', () => {
  it('knows what can be a code before any request', () => {
    for (const ok of ['K7QM-4XPA', 'k7qm 4xpa', 'K7QM4XPA', 'K7QM-4XPA-K7QM-4XPA']) {
      expect(isCode(ok), ok).toBe(true);
    }
    for (const bad of ['', 'K7QM', 'K7QM-4XP0', 'K7QM-4XPI', 'K7QM-4XPAB', 'K7QM-4XPA-K7QM']) {
      expect(isCode(bad), bad).toBe(false);
    }
    expect(isPairLink('  paigares://pair?s=a&c=b ')).toBe(true);
    expect(isPairLink('http://127.0.0.1:8795')).toBe(false);
  });

  it('says a code character by character', () => {
    expect(spokenCode('K7QM-4XPA')).toBe('K 7 Q M, 4 X P A');
  });
});

describe('where a failure shows', () => {
  it('puts address and code mistakes under their field', () => {
    expect(pairFailure(failed('error.pair_https'), 'check').at).toBe('address');
    expect(pairFailure(failed('error.pair_address'), 'check').at).toBe('address');
    for (const key of ['invalid', 'expired', 'used', 'malformed']) {
      expect(pairFailure(failed(`error.pair_code_${key}`), 'connect').at, key).toBe('code');
    }
    expect(pairFailure(failed('error.pair_rate_limited'), 'connect').at).toBe('code');
  });

  it('counts the tries only when the home server does', () => {
    expect(pairFailure(failed('error.pair_code_invalid'), 'connect').extra).toBeUndefined();
    expect(
      pairFailure(failed('error.pair_code_invalid', { tries_left: 3 }), 'connect').extra,
    ).toContain('3');
  });

  it('offers a retry only where one helps', () => {
    expect(pairFailure(failed('error.pair_unreachable'), 'check')).toMatchObject({
      at: 'block',
      retry: true,
    });
    expect(pairFailure(new Error('anything'), 'check').retry).toBe(true);
    expect(pairFailure(failed('error.pair_failed'), 'connect')).toMatchObject({
      at: 'block',
      retry: true,
    });
    expect(pairFailure(failed('error.pair_version_app'), 'check').retry).toBe(false);
    expect(pairFailure(failed('error.pair_fingerprint'), 'connect').retry).toBe(false);
  });
});

describe('the time of the last sync', () => {
  it('is the time today and the day before that', () => {
    const now = new Date(2026, 11, 20, 15, 0).getTime();
    expect(formatSynced(new Date(2026, 11, 20, 14, 2).getTime(), 'de', now)).toBe('14:02');
    expect(formatSynced(new Date(2026, 11, 19, 14, 2).getTime(), 'de', now)).toBe(
      '19.12.2026, 14:02',
    );
    expect(formatSynced(new Date(2026, 11, 19, 14, 2).getTime(), 'en', now)).toContain(
      '19 Dec 2026',
    );
  });
});
