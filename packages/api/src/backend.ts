// The one seam between the Svelte UI and the Rust core (architecture §3; docs/api/test1.md).
//
// Implementations: TauriBackend (src/tauri.ts: Tauri IPC `call`, `call_bin`, `subscribe`) and
// MockBackend (src/mock.ts: in memory, for UI work and browser e2e). Only src/tauri.ts may import
// @tauri-apps/api; eslint.config.js enforces that.

import type { Api, OpName } from './generated/api';
import type { ApiError, ApiEvent, ErrorCode, ErrorParam, Topic } from './model';

/** The request of an operation: its JSON arguments, plus `payload` for a `command_bin`. */
export type Req<K extends OpName> = Api[K]['req'];
/** The response of an operation: JSON, or the ink batch bytes of a `query_bin`. */
export type Res<K extends OpName> = Api[K]['res'];

/** The typed connection to a core. */
export interface Backend {
  /** Runs a command or query. Rejects with a {@link BackendError}. */
  call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>>;
  /**
   * Subscribes to events of the given topics; the returned function unsubscribes. Events of a
   * session's own commands arrive too; ink events carry the session id so it can skip them.
   */
  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void;
}

/** A failed call. Carries the API error; the UI shows `msgKey` through the i18n messages. */
export class BackendError extends Error {
  readonly code: ErrorCode;
  readonly msgKey: string;
  readonly params: Readonly<Record<string, ErrorParam>>;
  readonly requestId: string | undefined;
  readonly retryable: boolean;

  constructor(error: ApiError) {
    super(`${error.code} (${error.msg_key})`);
    this.name = 'BackendError';
    this.code = error.code;
    this.msgKey = error.msg_key;
    this.params = error.params ?? {};
    this.requestId = error.request_id ?? undefined;
    this.retryable = error.retryable;
  }

  /** Wraps whatever a transport rejected with: an API error, an error envelope, or anything else. */
  static from(reason: unknown): BackendError {
    if (reason instanceof BackendError) return reason;
    if (isApiError(reason)) return new BackendError(reason);
    if (isRecord(reason) && isApiError(reason['error'])) return new BackendError(reason['error']);
    return new BackendError({ code: 'internal', msg_key: 'error.internal', retryable: true });
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** Whether a value has the shape of an {@link ApiError}. */
export function isApiError(value: unknown): value is ApiError {
  return (
    isRecord(value) &&
    typeof value['code'] === 'string' &&
    typeof value['msg_key'] === 'string' &&
    typeof value['retryable'] === 'boolean'
  );
}
