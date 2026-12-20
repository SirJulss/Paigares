// The home server of the MockBackend: pairing, the sync status and the device list in memory,
// for UI work, browser e2e and the beauty shots (docs/screens/pair.md, "States").
//
// It follows crates/core/src/server.rs where the UI can tell: a pairing link fills address and
// code, plain http:// is only for this device, a code has 8 or 16 characters of the server's
// alphabet, and nothing changes unless the code was accepted. It opens no connection; the
// scenario says how the "server" answers.

import { BackendError } from './backend';
import type {
  ApiError,
  ApiEvent,
  DeviceId,
  ErrorCode,
  ErrorParam,
  PairCodeShown,
  PairedDevice,
  PairedDevices,
  ServerIdentity,
  ServerStatus,
} from './model';

/**
 * How the mock's home server behaves:
 * - `none`: not paired; a check and a connect work (the default);
 * - `ok`: paired and connected, three devices;
 * - `offline`: paired, no connection: no code, no device list;
 * - `revoked`: the home server removed this device;
 * - `unreachable`: not paired, and nothing answers at any address;
 * - `codewrong`, `codeexpired`, `codeused`, `ratelimit`: not paired; a check works, the
 *   connect is refused that way;
 * - `shortcode`: paired; a shown code expires after two seconds.
 */
export type MockServerKind =
  | 'none'
  | 'ok'
  | 'offline'
  | 'revoked'
  | 'unreachable'
  | 'codewrong'
  | 'codeexpired'
  | 'codeused'
  | 'ratelimit'
  | 'shortcode';

export const MOCK_SERVER_KINDS: readonly MockServerKind[] = [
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

const NAME = 'Heimserver';
const ADDRESS = 'http://127.0.0.1:8795';
const CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
const CODE_TTL_MS = 10 * 60 * 1000;
const LINK_PREFIX = 'paigares://pair?';
const THIS_DEVICE: DeviceId = '01KCB0JR0000000000000000D1';

function fail(
  code: ErrorCode,
  msgKey: string,
  params: Record<string, ErrorParam> = {},
): BackendError {
  const error: ApiError = { code, msg_key: msgKey, params, retryable: code === 'unavailable' };
  return new BackendError(error);
}

/** A typed code as the server compares it, or `null` when it cannot be a code. */
export function parseCode(text: string): string | null {
  const code = [...text.toUpperCase()].filter((c) => /[A-Z0-9]/.test(c)).join('');
  const length = code.length === 8 || code.length === 16;
  return length && [...code].every((c) => CODE_ALPHABET.includes(c)) ? code : null;
}

interface Address {
  address: string;
  host: string;
}

/** Splits an address as the core does, as far as the UI can tell. */
function parseAddress(text: string): Address {
  const typed = text.trim();
  const match = /^(?:(https?|wss?):\/\/)?(\[[0-9a-f:.]+\]|[a-z0-9.-]+)(?::(\d{1,5}))?\/?$/i.exec(
    typed,
  );
  if (!match) throw fail('bad_request', 'error.pair_address');
  const [, scheme, host = '', port] = match;
  const loopback = /^(127\.\d+\.\d+\.\d+|\[::1\]|localhost)$/i.test(host);
  const tls = scheme ? /^(https|wss)$/i.test(scheme) : !loopback;
  if (!tls && !loopback) throw fail('bad_request', 'error.pair_https');
  // The mock has no certificates: TLS always lacks its fingerprint.
  if (tls) throw fail('bad_request', 'error.pair_certificate');
  const name = host.toLowerCase() === 'localhost' ? '127.0.0.1' : host.toLowerCase();
  const authority = `${name}:${port ?? '80'}`;
  return { address: `http://${authority}`, host: authority };
}

function parseLink(text: string): { address: string; code: string } | null {
  const typed = text.trim();
  if (!typed.toLowerCase().startsWith(LINK_PREFIX)) return null;
  const params = new URLSearchParams(typed.slice(LINK_PREFIX.length));
  const [address, code] = [params.get('s'), params.get('c')];
  return address && code ? { address, code } : null;
}

/** The home server side of a {@link MockBackend}. */
export class MockHomeServer {
  readonly #kind: MockServerKind;
  readonly #now: () => number;
  readonly #emit: (events: ApiEvent[]) => void;
  readonly #courses: () => number;
  #status: ServerStatus;
  #devices: PairedDevice[];
  #codes = 0;

  constructor(
    kind: MockServerKind,
    now: () => number,
    emit: (events: ApiEvent[]) => void,
    courses: () => number,
  ) {
    this.#kind = kind;
    this.#now = now;
    this.#emit = emit;
    this.#courses = courses;
    const paired = kind === 'ok' || kind === 'offline' || kind === 'shortcode';
    const day = 86_400_000;
    this.#devices = paired
      ? [
          {
            id: THIS_DEVICE,
            name: 'Linux',
            platform: 'linux',
            paired: now() - 40 * day,
            this: true,
          },
          {
            id: '01KCB0JR0000000000000000D2',
            name: 'Android',
            platform: 'android',
            paired: now() - 12 * day,
            this: false,
          },
          {
            id: '01KCB0JR0000000000000000D3',
            name: 'Windows',
            platform: 'windows',
            paired: now() - 2 * day,
            this: false,
          },
        ]
      : [];
    if (paired) {
      this.#status = {
        state: kind === 'offline' ? 'offline' : 'connected',
        name: NAME,
        address: ADDRESS,
        device: THIS_DEVICE,
        last_synced: now() - (kind === 'offline' ? 3 * 3_600_000 : 4 * 60_000),
      };
    } else if (kind === 'revoked') {
      this.#status = { state: 'revoked', name: NAME, address: ADDRESS, device: THIS_DEVICE };
    } else {
      this.#status = { state: 'none' };
    }
  }

  status(): ServerStatus {
    return this.#status;
  }

  check(typed: string): ServerIdentity {
    const link = parseLink(typed);
    const { address, host } = parseAddress(link ? link.address : typed);
    if (this.#kind === 'unreachable') throw fail('unavailable', 'error.pair_unreachable');
    const identity: ServerIdentity = { name: NAME, address, host, courses: this.#courses() };
    if (link) identity.code = link.code;
    return identity;
  }

  connect(typed: string, code: string): ServerStatus {
    if (parseCode(code) === null) throw fail('bad_request', 'error.pair_code_malformed');
    const { address } = parseAddress(typed);
    switch (this.#kind) {
      case 'unreachable':
        throw fail('unavailable', 'error.pair_failed');
      case 'codewrong':
        throw fail('unauthorized', 'error.pair_code_invalid', { tries_left: 3 });
      case 'codeexpired':
        throw fail('unauthorized', 'error.pair_code_expired');
      case 'codeused':
        throw fail('unauthorized', 'error.pair_code_used');
      case 'ratelimit':
        throw fail('rate_limited', 'error.pair_rate_limited', { retry_after_s: 600 });
      default:
    }
    const now = this.#now();
    this.#devices = [
      { id: THIS_DEVICE, name: 'Linux', platform: 'linux', paired: now, this: true },
    ];
    this.#status = {
      state: 'connected',
      name: NAME,
      address,
      device: THIS_DEVICE,
      last_synced: now,
    };
    this.#emit([{ type: 'server_changed', status: this.#status }]);
    return this.#status;
  }

  #paired(): void {
    if (this.#status.state === 'none' || this.#status.state === 'revoked') {
      throw fail('conflict', 'error.server_none');
    }
  }

  pairCode(): PairCodeShown {
    this.#paired();
    if (this.#status.state === 'offline') throw fail('unavailable', 'error.pair_show_offline');
    const codes = ['K7QM-4XPA', 'R2DW-9HTC', 'M5XB-3KNE'];
    const code = codes[this.#codes++ % codes.length] ?? 'K7QM-4XPA';
    const address = this.#status.address ?? ADDRESS;
    const ttl = this.#kind === 'shortcode' ? 2000 : CODE_TTL_MS;
    return {
      code,
      expires: this.#now() + ttl,
      address,
      link: `${LINK_PREFIX}s=${encodeURIComponent(address)}&c=${code}`,
    };
  }

  devices(): PairedDevices {
    this.#paired();
    if (this.#status.state === 'offline') throw fail('unavailable', 'error.devices_offline');
    return { devices: this.#devices };
  }

  revoke(device: DeviceId): PairedDevices {
    this.devices();
    const found = this.#devices.find((d) => d.id === device);
    if (!found) throw fail('not_found', 'error.device_unknown');
    if (found.this) {
      this.#devices = [];
      this.#status = { state: 'none' };
      this.#emit([{ type: 'server_changed', status: this.#status }]);
      return { devices: [] };
    }
    this.#devices = this.#devices.filter((d) => d.id !== device);
    return { devices: this.#devices };
  }
}
