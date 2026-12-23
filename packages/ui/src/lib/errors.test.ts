import type { ApiError } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { modelErrorText } from './errors';

describe('modelErrorText', () => {
  const error = (msg_key: string, params?: ApiError['params']): ApiError => ({
    code: 'internal',
    msg_key,
    retryable: true,
    ...(params ? { params } : {}),
  });

  it('says how much space is missing, in readable sizes', () => {
    const text = modelErrorText(
      error('error.model_space', { needed: 1_820_000_000, free: 640_000_000 }),
      'de',
    );
    expect(text).toContain('1,8 GB');
    expect(text).toContain('640 MB');
  });

  it('has a text of its own for every reason, and one for a reason it does not know', () => {
    const keys = ['network', 'space', 'hash', 'write', 'other'];
    const texts = keys.map((k) => modelErrorText(error(`error.model_${k}`), 'de'));
    expect(new Set(texts).size).toBe(keys.length);
    expect(texts.join()).not.toContain('undefined');
  });
});
