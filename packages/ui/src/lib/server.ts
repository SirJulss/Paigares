// Helpers of the home server screens (docs/screens/pair.md): what a typed code may be, which
// message a failed call gets, and how times and codes are written.

import { BackendError, type PairedDevice, type ServerStatus } from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import type { Locale } from './locale';

/** The alphabet of pairing codes (crates/model/src/hub.rs): no 0, O, 1 or I. */
const CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

/** Whether a typed text can be a pairing code: 8 or 16 characters of the code alphabet. */
export function isCode(text: string): boolean {
  const code = [...text.toUpperCase()].filter((c) => /[A-Z0-9]/.test(c));
  return (code.length === 8 || code.length === 16) && code.every((c) => CODE_ALPHABET.includes(c));
}

/** Whether a pasted text is a pairing link. */
export function isPairLink(text: string): boolean {
  return text.trim().toLowerCase().startsWith('paigares://pair?');
}

/**
 * Where a failed pairing call shows: under the address or the code field. A failure that is
 * about the home server at that address (no answer, a version, a certificate, a connect that did
 * not go through) shows in the address field's line too, in place of its hint, so the form never
 * changes its layout.
 */
export interface PairFailure {
  at: 'address' | 'code' | 'server';
  text: string;
  /** A second sentence under the code field ("Noch 3 Versuche."). */
  extra?: string;
  /** Whether Erneut versuchen makes sense. */
  retry: boolean;
  /** A failure at the address itself (no answer there): the address field is marked too. */
  invalid?: boolean;
}

/** What the failed call was about: the address as typed and, once known, the home server's name. */
export interface PairTarget {
  address: string;
  name?: string;
}

/** The message of a failed `server.check` or `server.connect` (docs/screens/pair.md, Behaves). */
export function pairFailure(
  error: unknown,
  during: 'check' | 'connect',
  target: PairTarget,
): PairFailure {
  const key = error instanceof BackendError ? error.msgKey : '';
  const params = error instanceof BackendError ? error.params : {};
  switch (key) {
    case 'error.pair_address':
      return { at: 'address', text: m.error_pair_address(), retry: false };
    case 'error.pair_https':
      return { at: 'address', text: m.error_pair_https(), retry: false };
    case 'error.pair_link':
      return { at: 'address', text: m.error_pair_link(), retry: false };
    case 'error.pair_code_malformed':
      return { at: 'code', text: m.error_pair_code_length(), retry: false };
    case 'error.pair_code_invalid': {
      const left = Number(params['tries_left']);
      const failure: PairFailure = { at: 'code', text: m.error_pair_code_wrong(), retry: false };
      if (Number.isFinite(left) && left > 0) failure.extra = m.pair_tries_left({ count: left });
      return failure;
    }
    case 'error.pair_code_expired':
      return { at: 'code', text: m.error_pair_code_expired(), retry: false };
    case 'error.pair_code_used':
      return { at: 'code', text: m.error_pair_code_used(), retry: false };
    case 'error.pair_rate_limited':
      return { at: 'code', text: m.error_pair_rate(), retry: false };
    case 'error.pair_certificate':
      return { at: 'server', text: m.error_pair_certificate(), retry: false };
    case 'error.pair_fingerprint':
      return { at: 'server', text: m.error_pair_fingerprint(), retry: false };
    case 'error.pair_version_app':
      return { at: 'server', text: m.error_pair_version_app(), retry: false };
    case 'error.pair_version_server':
      return { at: 'server', text: m.error_pair_version_server(), retry: false };
    default:
      // No answer, or anything this UI does not know: nothing was changed, and trying again
      // is the way out. The message names what was tried.
      return during === 'check' || key === 'error.pair_unreachable' || target.name === undefined
        ? {
            at: 'server',
            text: m.error_pair_unreachable({ address: target.address }),
            retry: true,
            invalid: true,
          }
        : { at: 'server', text: m.error_pair_failed({ name: target.name }), retry: true };
  }
}

/**
 * Whether an address points at this computer (127.0.0.0/8, ::1 or localhost): a home server
 * there is reachable without https://, but only from this computer.
 */
export function isLoopback(address: string): boolean {
  let host: string;
  try {
    host = new URL(address).hostname.toLowerCase();
  } catch {
    return false;
  }
  return /^127(?:\.\d{1,3}){3}$/.test(host) || host === '[::1]' || host === 'localhost';
}

const tag = (locale: Locale) => (locale === 'de' ? 'de-DE' : 'en-GB');

/** A time of day: "14:32". */
export function formatTime(ms: number, locale: Locale): string {
  return new Intl.DateTimeFormat(tag(locale), { hour: '2-digit', minute: '2-digit' }).format(ms);
}

/** When the device last synced: the time today, the day and time before ("19.12.2026, 14:02"). */
export function formatSynced(ms: number, locale: Locale, now = Date.now()): string {
  const same = new Date(ms).toDateString() === new Date(now).toDateString();
  if (same) return formatTime(ms, locale);
  return new Intl.DateTimeFormat(tag(locale), {
    day: locale === 'de' ? '2-digit' : 'numeric',
    month: locale === 'de' ? '2-digit' : 'short',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(ms);
}

/** A code as a screen reader should say it: character by character, groups apart. */
export function spokenCode(code: string): string {
  return code
    .split('-')
    .map((group) => [...group].join(' '))
    .join(', ');
}

/** Where the UI keeps the device list it last saw, for when the home server cannot answer. */
export const DEVICES_STORAGE_KEY = 'paigares.server.devices';

interface KnownDevices {
  address: string;
  device: string;
  devices: PairedDevice[];
}

function storage(): Storage | undefined {
  try {
    return localStorage;
  } catch {
    return undefined;
  }
}

function isDevice(value: unknown): value is PairedDevice {
  if (typeof value !== 'object' || value === null) return false;
  const d = value as Record<string, unknown>;
  return (
    typeof d['id'] === 'string' &&
    typeof d['name'] === 'string' &&
    typeof d['platform'] === 'string' &&
    typeof d['paired'] === 'number' &&
    typeof d['this'] === 'boolean'
  );
}

/**
 * Keeps the device list as the home server last sent it, for this pairing (address and this
 * device). Without a connection the section shows it read-only instead of an empty place.
 */
export function rememberDevices(status: ServerStatus | undefined, devices: PairedDevice[]): void {
  if (!status?.address || !status.device) return;
  const known: KnownDevices = { address: status.address, device: status.device, devices };
  try {
    storage()?.setItem(DEVICES_STORAGE_KEY, JSON.stringify(known));
  } catch {
    // A full or blocked storage only costs the list while offline.
  }
}

/** The device list last seen for this pairing, or `undefined` when there is none. */
export function knownDevices(status: ServerStatus | undefined): PairedDevice[] | undefined {
  if (!status?.address || !status.device) return undefined;
  let known: unknown;
  try {
    known = JSON.parse(storage()?.getItem(DEVICES_STORAGE_KEY) ?? 'null');
  } catch {
    return undefined;
  }
  if (typeof known !== 'object' || known === null) return undefined;
  const { address, device, devices } = known as Partial<KnownDevices>;
  if (address !== status.address || device !== status.device) return undefined;
  return Array.isArray(devices) && devices.every(isDevice) ? devices : undefined;
}

/** Forgets the remembered list: the device left its home server or was removed. */
export function forgetDevices(): void {
  try {
    storage()?.removeItem(DEVICES_STORAGE_KEY);
  } catch {
    // Nothing to forget.
  }
}

/** Copies text to the system clipboard; answers whether it worked. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // A webview without the asynchronous clipboard: the old command on a selection.
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', '');
    area.style.position = 'fixed';
    area.style.opacity = '0';
    // Inside an open modal dialog the rest of the page is inert, and an inert field cannot be
    // selected; the field goes into the dialog then.
    (document.querySelector('dialog[open]') ?? document.body).append(area);
    area.select();
    let copied: boolean;
    try {
      copied = document.execCommand('copy');
    } catch {
      copied = false;
    }
    area.remove();
    return copied;
  }
}
