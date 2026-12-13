// The shared vocabulary of the core and the UI, as JSON on the wire.
//
// Hand-written from crates/model until `cargo xtask codegen` writes these types with ts-rs; the
// codegen check then keeps them equal to the Rust types. Field names follow serde (snake_case).
// Keys that the Rust side omits when empty (`skip_serializing_if`) are optional here.

/** A UUIDv7 (or a deterministic UUIDv8) in 26-character Crockford base32, sortable as text. */
export type Id = string;
export type UserId = Id;
export type DeviceId = Id;
export type DocId = Id;
export type SectionId = Id;
export type StrokeId = Id;
export type ItemId = Id;
export type CardId = Id;
export type CorrectionId = Id;
export type MarkId = Id;
export type ReviewId = Id;

/** A BLAKE3-256 content hash: 64 lower-case hex digits. Blobs are stored and fetched by it. */
export type Hash = string;

/** The sync and RPC protocol version this build speaks. */
export const PROTOCOL = 1;

/**
 * How often an action is used: M several times a minute, L every lecture, W weekly, R rarely.
 * At rest a screen shows only M and L actions (plan, P3).
 */
export type Frequency = 'M' | 'L' | 'W' | 'R';

/** Device or hub. */
export type CoreRole = 'device' | 'hub';

/** What the web UI of the home server offers; `auto` is resolved before it reaches a client. */
export type WebMode = 'off' | 'view' | 'edit' | 'auto';

/** Whether the home server reads handwriting: off is mode (b), on is mode (a). */
export type RecognitionMode = 'off' | 'on';

/** The device setting "Handschrift lesen". */
export type ReadingRoute = 'auto' | 'device' | 'server' | 'off';

/** Hardware a recognition backend runs on. */
export type Accel = 'cpu' | 'vulkan' | 'cuda' | 'metal' | 'opencl';

/** Optional server features. `unknown` is a feature from a newer server. */
export type Feature = 'sharing' | 'presence' | 'history' | 'search' | 'backup' | 'unknown';

/** A person's role in a course. */
export type Role = 'owner' | 'editor' | 'viewer';

/** The kind of a section ("Termin" in the data model; the UI always names the kind). */
export type SectionKind = 'lecture' | 'tutorial' | 'sheet' | 'exam';

/** A private mark: ★ Wichtig, ? Unklar, ☐ Zu erledigen. */
export type MarkKind = 'star' | 'question' | 'todo';

/** Pen tools. */
export type Tool = 'fountain' | 'ballpoint' | 'pencil' | 'highlighter';

/** Ink colours by id; teal exists only for strokes imported from 0.3. */
export type InkId = 'ink' | 'blue' | 'red' | 'green' | 'orange' | 'violet' | 'teal' | 'grey';

/** Highlighter colours by id. */
export type HighlighterId = 'yellow' | 'green' | 'blue' | 'pink' | 'orange';

/** What a core (device or hub) can do. Served by `GET /api/v1/capabilities` and pushed in `Welcome`. */
export interface Capabilities {
  /** The protocol version, see {@link PROTOCOL}. */
  protocol: number;
  role: CoreRole;
  /** The signed-in person, when there is one. */
  user?: UserSummary;
  /** Pen and touch hardware; devices only. */
  input?: InputCaps;
  web: WebCaps;
  recognition: RecognitionCaps;
  typeset: TypesetCaps;
  /** Quota and usage; servers only. */
  storage?: StorageCaps;
  limits: Limits;
  /** The server mirrors model downloads for its users. */
  models_mirror: boolean;
  features: Feature[];
}

/** The signed-in person. */
export interface UserSummary {
  id: UserId;
  name: string;
  admin: boolean;
}

/** Pen and touch hardware of a device, as far as the input layer can tell. */
export interface InputCaps {
  pen: boolean;
  pressure: boolean;
  tilt: boolean;
  eraser: boolean;
  barrel: boolean;
  touch: boolean;
}

/** What the web UI offers; the mode is effective (never `auto`). */
export interface WebCaps {
  mode: WebMode;
}

/** Who reads handwriting and how. */
export interface RecognitionCaps {
  mode: RecognitionMode;
  /** The server also reads pages of devices set to "Heimserver". */
  accepts_device_pages: boolean;
  /** Version of the segmentation kernel. A client with an older kernel writes no readings. */
  kernel: number;
  models: ModelInfo[];
  backend?: BackendInfo;
  queue?: QueueInfo;
}

/** An installed recognition model. */
export interface ModelInfo {
  /** Manifest id, for example `qwen3.5-2b-q8`. */
  id: string;
  role: 'reader' | 'math';
  /** A reading of a higher-ranked model is shown first. */
  rank: number;
  /** Trained on non-commercial data: opt-in only, never bundled. */
  nc_trained?: boolean;
}

/** A recognition backend. */
export interface BackendInfo {
  /** For example `llama-server`. */
  kind: string;
  accel: Accel;
  /** Parallel jobs: 1 on CPU, 2 to 4 on GPU. */
  slots: number;
}

/** The reading queue. */
export interface QueueInfo {
  depth: number;
  oldest_s: number;
  eta_s: number;
}

/** PDF and LaTeX engines. */
export interface TypesetCaps {
  engines: 'typst'[];
  latex: LatexCaps;
}

/** The sandboxed TeX container (`latexd`), server only. */
export interface LatexCaps {
  available: boolean;
  engines: ('pdflatex' | 'lualatex')[];
}

/** Quota and usage of the signed-in person. */
export interface StorageCaps {
  quota_bytes: number;
  used_bytes: number;
}

/** Size limits in bytes. */
export interface Limits {
  ws_frame: number;
  update_batch: number;
  blob_max: number;
  upload_chunk: number;
}

/** The answer of `GET /api/v1/hello` (no authentication). */
export interface ServerHello {
  /** Always "paigares". */
  server: string;
  version: string;
  protocol: number;
  /** Oldest app version the server accepts (semver). */
  min_client: string;
  /** The server installation; stays the same while its data lives. */
  instance: string;
  /** The name the owner gave the server, shown when pairing. */
  name: string;
  kernel: number;
  auth: AuthMethod[];
  /** The server's clock when it answered, in ms since the Unix epoch. */
  time: number;
}

/** A way to sign in to a home server. */
export type AuthMethod = 'token' | 'pairing' | 'tailscale';

/** The body of every error response: `{"error": {code, msg_key, params, request_id, retryable}}`. */
export interface ErrorEnvelope {
  error: ApiError;
}

/** An API error. The UI translates `msg_key`; the core never sends UI text. */
export interface ApiError {
  code: ErrorCode;
  /** `error.<code>` unless a more specific message exists. */
  msg_key: string;
  params?: Record<string, ErrorParam>;
  /** Id of the request in the server log. */
  request_id?: string;
  /** Whether the same request may succeed later. */
  retryable: boolean;
}

/** A value for an error message. */
export type ErrorParam = number | string;

/** Error codes of the API. `unknown` is a code from a newer server. */
export type ErrorCode =
  | 'bad_request'
  | 'unauthorized'
  | 'forbidden'
  | 'not_found'
  | 'conflict'
  | 'payload_too_large'
  | 'rejected'
  | 'upgrade_required'
  | 'rate_limited'
  | 'internal'
  | 'not_implemented'
  | 'unavailable'
  | 'storage_full'
  | 'unknown';
