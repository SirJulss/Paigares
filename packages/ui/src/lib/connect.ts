// Which core the UI talks to. Inside the Tauri apps: the core over IPC (TauriBackend). In a plain
// browser (development, e2e, beauty shots): the MockBackend of @paigares/api, chosen by the URL:
//
//   ?mock=empty      a fresh profile (the default): the first start
//   ?mock=demo       seven courses with lectures and a little ink, in the UI language
//   ?mock=fail       every call fails, to show the error states
//   ?mock=<scenario> the demo data in a state of the Test 3 screens (MOCK_SCENARIOS of
//                    @paigares/api/mock): latex-invalid, no-reader, no-model, model-fail,
//                    no-download, no-runtime, reader-failing, reader-offline, typeset-fail,
//                    export, export-writefail, export-typesetfail, and the PDF import: pdf,
//                    pdf-large, pdf-corrupt, pdf-encrypted, pdf-savefail, pdf-notpdf, pdf-notext
//   &latency=1500    every call waits this long, to show the loading states
//   &server=ok       how the mock's home server behaves (MockServerKind: ok, offline, revoked,
//                    unreachable, codewrong, codeexpired, codeused, ratelimit, shortcode)
//
// Each backend is loaded only when it is used, so the app build never carries the mock's demo
// data into the Tauri shell's hot path.

import type { ApiEvent, Backend, OpName, Req, Res, Topic } from '@paigares/api';
import { BackendError } from '@paigares/api';
import type { MockScenario, MockServerKind } from '@paigares/api/mock';
import type { Locale } from './locale';

export type MockKind = 'empty' | 'demo' | 'fail';

/** The scenarios of the Test 3 screens (`MOCK_SCENARIOS` of @paigares/api/mock, loaded lazily). */
const SCENARIOS: readonly MockScenario[] = [
  'latex-invalid',
  'no-reader',
  'no-model',
  'model-fail',
  'no-download',
  'no-runtime',
  'reader-failing',
  'reader-offline',
  'typeset-fail',
  'export',
  'export-writefail',
  'export-typesetfail',
  'pdf',
  'pdf-large',
  'pdf-corrupt',
  'pdf-encrypted',
  'pdf-savefail',
  'pdf-notpdf',
  'pdf-notext',
];

const SERVER_KINDS: readonly MockServerKind[] = [
  'none',
  'ok',
  'offline',
  'revoked',
  'unreachable',
  'codewrong',
  'codeexpired',
  'codeused',
  'ratelimit',
  'shortcode',
];

/**
 * What the URL asks for; anything unknown falls back to the first start. A scenario is the demo
 * data in that state.
 */
export function mockOptions(search: string): {
  kind: MockKind;
  latencyMs: number;
  scenario?: MockScenario;
  server?: MockServerKind;
} {
  const params = new URLSearchParams(search);
  const kind = params.get('mock');
  const latency = Number(params.get('latency') ?? 0);
  const scenario = SCENARIOS.find((s) => s === kind);
  const server = SERVER_KINDS.find((k) => k !== 'none' && k === params.get('server'));
  return {
    kind: scenario ? 'demo' : kind === 'demo' || kind === 'fail' ? kind : 'empty',
    latencyMs: Number.isFinite(latency) && latency > 0 ? Math.min(latency, 10_000) : 0,
    ...(scenario ? { scenario } : {}),
    ...(server ? { server } : {}),
  };
}

/** A backend whose every call fails after the session opened: the error states. */
class FailingBackend implements Backend {
  readonly #inner: Backend;
  constructor(inner: Backend) {
    this.#inner = inner;
  }
  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    if (name === 'session.open' || name === 'session.close') return this.#inner.call(name, args);
    throw new BackendError({ code: 'internal', msg_key: 'error.internal', retryable: true });
  }
  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    return this.#inner.events(topics, onEvent);
  }
}

/** The mock of this window, where there is one: it stands in for the app's native side. */
let mockDrop: ((name: string, bytes: Uint8Array) => void) | undefined;

/**
 * A file dropped on the window in a browser: the mock grants it as the app's native side does
 * and announces it with `file_dropped`. Inside the app the native side takes every drop itself
 * (ADR-0017); a browser without the mock imports nothing.
 */
export function browserDrop(name: string, bytes: Uint8Array): void {
  mockDrop?.(name, bytes);
}

/** Whether the page runs inside a Tauri shell. */
export function inTauri(): boolean {
  return '__TAURI_INTERNALS__' in globalThis;
}

/** Whether this is a phone or tablet with Android, where nobody installs a program on a PATH. */
export function onAndroid(userAgent = navigator.userAgent): boolean {
  return /\bAndroid\b/.test(userAgent);
}

/**
 * Closes this window for good. The shell does not ask the page again (lib/closing.svelte.ts). A
 * browser closes only a window that a script opened.
 */
export async function closeWindow(): Promise<void> {
  if (!inTauri()) {
    window.close();
    return;
  }
  const { destroyWindow } = await import('@paigares/api/tauri');
  await destroyWindow();
}

/** The backend for this window. */
export async function createBackend(locale: Locale, search = location.search): Promise<Backend> {
  if (inTauri()) {
    const { TauriBackend } = await import('@paigares/api/tauri');
    return new TauriBackend();
  }
  const { MockBackend, demoBackend } = await import('@paigares/api/mock');
  const { kind, latencyMs, scenario, server } = mockOptions(search);
  const mock =
    kind === 'demo'
      ? demoBackend(locale, {
          latencyMs,
          ...(server ? { server } : {}),
          ...(scenario ? { scenario } : {}),
        })
      : new MockBackend({ latencyMs, ...(server ? { server } : {}) });
  // Browser e2e reads what the UI stored through the same contract (e2e/tests/flows.spec.ts).
  Object.assign(globalThis, { paigaresMock: mock });
  mockDrop = (name, bytes) => void mock.dropPdf(name, bytes);
  return kind === 'fail' ? new FailingBackend(mock) : mock;
}
