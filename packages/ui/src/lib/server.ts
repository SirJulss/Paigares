// Helpers of the home server screens (docs/screens/pair.md): what a typed code may be, which
// message a failed call gets, and how times and codes are written.

import { BackendError } from '@paigares/api';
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

/** Where a failed pairing call shows: under a field, or as a block with a way out. */
export interface PairFailure {
  at: 'address' | 'code' | 'block';
  /** The heading of a block. */
  title?: string;
  text: string;
  /** A second line under the code field ("Noch 3 Versuche."). */
  extra?: string;
  /** Whether Erneut versuchen makes sense. */
  retry: boolean;
}

/** The message of a failed `server.check` or `server.connect` (docs/screens/pair.md, Behaves). */
export function pairFailure(error: unknown, during: 'check' | 'connect'): PairFailure {
  const key = error instanceof BackendError ? error.msgKey : '';
  const params = error instanceof BackendError ? error.params : {};
  switch (key) {
    case 'error.pair_address':
      return { at: 'address', text: m.error_pair_address(), retry: false };
    case 'error.pair_https':
      return { at: 'address', text: m.error_pair_https(), retry: false };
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
      return { at: 'block', text: m.error_pair_certificate(), retry: false };
    case 'error.pair_fingerprint':
      return { at: 'block', text: m.error_pair_fingerprint(), retry: false };
    case 'error.pair_version_app':
      return { at: 'block', text: m.error_pair_version_app(), retry: false };
    case 'error.pair_version_server':
      return { at: 'block', text: m.error_pair_version_server(), retry: false };
    default:
      // No answer, or anything this UI does not know: nothing was changed, and trying again
      // is the way out.
      return during === 'check' || key === 'error.pair_unreachable'
        ? {
            at: 'block',
            title: m.pair_unreachable_title(),
            text: m.pair_unreachable_body(),
            retry: true,
          }
        : { at: 'block', text: m.error_pair_failed(), retry: true };
  }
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
    document.body.append(area);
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
