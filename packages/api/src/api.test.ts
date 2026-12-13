import { describe, expect, it } from 'vitest';
import { BackendError, isApiError, type Capabilities } from './index';

/** The example from architecture §7 as a home server in mode (a) serves it. */
const example = {
  protocol: 1,
  role: 'hub',
  user: { id: '01JF8ZQ3M5V0D6Y4B2T9K7R1HC', name: 'Anna', admin: true },
  web: { mode: 'edit' },
  recognition: {
    mode: 'on',
    accepts_device_pages: true,
    kernel: 1,
    models: [
      { id: 'qwen3.5-2b-q8', role: 'reader', rank: 90 },
      { id: 'uni-mumer-qwen3vl-2b-q8', role: 'math', rank: 95, nc_trained: true },
    ],
    backend: { kind: 'llama-server', accel: 'vulkan', slots: 2 },
    queue: { depth: 12, oldest_s: 8, eta_s: 30 },
  },
  typeset: { engines: ['typst'], latex: { available: true, engines: ['pdflatex', 'lualatex'] } },
  storage: { quota_bytes: 21474836480, used_bytes: 1830000000 },
  limits: { ws_frame: 262144, update_batch: 4194304, blob_max: 536870912, upload_chunk: 4194304 },
  models_mirror: true,
  features: ['sharing', 'presence', 'history', 'search', 'backup'],
} satisfies Capabilities;

describe('Capabilities', () => {
  it('fits the architecture example', () => {
    const caps: Capabilities = example;
    expect(caps.recognition.models[1]?.nc_trained).toBe(true);
    expect(caps.user?.name).toBe('Anna');
  });
});

describe('BackendError', () => {
  it('wraps an API error as Tauri rejects it', () => {
    const e = BackendError.from({
      code: 'not_implemented',
      msg_key: 'error.unknown_command',
      params: { command: 'strokes.add' },
      retryable: false,
    });
    expect(e.code).toBe('not_implemented');
    expect(e.msgKey).toBe('error.unknown_command');
    expect(e.params).toEqual({ command: 'strokes.add' });
    expect(e.retryable).toBe(false);
  });

  it('unwraps an error envelope as REST and RPC send it', () => {
    const e = BackendError.from({
      error: { code: 'rate_limited', msg_key: 'error.rate_limited', retryable: true },
    });
    expect(e.code).toBe('rate_limited');
    expect(e.requestId).toBeUndefined();
  });

  it('turns anything else into a retryable internal error', () => {
    const e = BackendError.from(new TypeError('Failed to fetch'));
    expect(e.code).toBe('internal');
    expect(e.retryable).toBe(true);
    expect(BackendError.from(e)).toBe(e);
  });

  it('recognises API errors by shape', () => {
    expect(isApiError({ code: 'conflict', msg_key: 'error.conflict', retryable: false })).toBe(
      true,
    );
    expect(isApiError({ code: 'conflict' })).toBe(false);
    expect(isApiError(null)).toBe(false);
  });
});
