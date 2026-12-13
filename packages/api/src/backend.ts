// The one seam between the Svelte UI and the Rust core (architecture §3).
//
// Implementations: TauriBackend (src/tauri.ts, Tauri IPC `call` and `subscribe`, blobs over the
// GET-only `pg://` scheme) and WsBackend (browsers: `wss://<host>/api/v1/rpc` plus HTTPS for
// blobs). Only src/tauri.ts may import @tauri-apps/api; eslint.config.js enforces that.

import type { ApiError, Capabilities, ErrorCode, ErrorParam, Hash } from './model';

/**
 * Every command and query of the core: name -> request and response. `cargo xtask codegen`
 * writes this map from the Rust `api!` list (M1). Until then the core answers every name with
 * `not_implemented`, so the map is empty and `call` accepts no name.
 */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type -- filled by codegen in M1
export interface Api {}

/** One entry of {@link Api}. */
export interface ApiEntry<Req, Res> {
  req: Req;
  res: Res;
}

/** What a subscription listens to: a topic of the core's event bus (typed by codegen in M1). */
export type Topic = string;

/** An event from the core. */
export interface ApiEvent {
  topic: Topic;
  data: unknown;
}

/** A blob as stored, or its thumbnail (240 px, rendered by the core). */
export type BlobVariant = 'raw' | 'thumb';

/** The typed connection to a core: in this app (Tauri) or on the home server (browser). */
export interface Backend {
  /** Runs a command or query. Rejects with a {@link BackendError}. */
  call<K extends keyof Api>(
    name: K,
    args: Api[K] extends ApiEntry<infer Req, unknown> ? Req : never,
  ): Promise<Api[K] extends ApiEntry<unknown, infer Res> ? Res : never>;
  /** Subscribes to events; the returned function unsubscribes. */
  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void;
  /** A URL the WebView may load directly: `pg://` in the apps, `/api/v1/blobs/…` in browsers. */
  blobUrl(hash: Hash, variant?: BlobVariant): string;
  /** Stores a file in the blob store and resolves with its hash. `onProgress` gets bytes sent. */
  upload(blob: Blob, onProgress?: (bytes: number) => void): Promise<Hash>;
  /** What the core can do right now. */
  capabilities(): Promise<Capabilities>;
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
    this.requestId = error.request_id;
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
