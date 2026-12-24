import type { ApiError, ReaderFailure } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { modelErrorText, readerProblemText, readerTextParts } from './errors';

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
    const keys = ['network', 'space', 'hash', 'busy', 'write', 'other'];
    const texts = keys.map((k) => modelErrorText(error(`error.model_${k}`), 'de'));
    expect(new Set(texts).size).toBe(keys.length);
    expect(texts.join()).not.toContain('undefined');
  });
});

describe('readerProblemText', () => {
  it('names the program that is missing and how to point to it', () => {
    const text = readerProblemText({ state: 'no_runtime' });
    expect(text).toContain('llama-server');
    expect(text).toContain('PAIGARES_LLAMA_SERVER');
  });

  it('says how the program failed, for every reason', () => {
    const reasons: ReaderFailure[] = [
      { kind: 'start' },
      { kind: 'exit', code: 127 },
      { kind: 'answer' },
    ];
    const texts = reasons.map((reason) => readerProblemText({ state: 'failing', reason }));
    expect(new Set(texts).size).toBe(reasons.length);
    expect(texts[1]).toContain('127');
    for (const text of texts) expect(text).toContain('llama-server');
  });

  it('comes apart into prose and the names one types, and loses nothing', () => {
    const text = readerProblemText({ state: 'no_runtime' });
    const parts = readerTextParts(text);
    expect(parts.filter((p) => p.name).map((p) => p.text)).toEqual([
      'llama-server',
      'PAIGARES_LLAMA_SERVER',
    ]);
    expect(parts.map((p) => p.text).join('')).toBe(text);
    expect(readerTextParts('Kein Name darin.')).toEqual([
      { text: 'Kein Name darin.', name: false },
    ]);
  });
});
