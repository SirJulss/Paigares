// The core answers with message keys (docs/api/test1.md §8); the UI says them in its language.
// Keys this UI does not know become the general message, which says what is safe.

import { BackendError, type ApiError } from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import { formatBytes } from './format';
import type { Locale } from './locale';

/** The message for a failed call, in the UI language. */
export function errorText(error: unknown): string {
  if (!(error instanceof BackendError)) return m.error_generic();
  switch (error.msgKey) {
    case 'error.title_empty':
      return m.error_title_empty();
    case 'error.title_too_long':
      return m.error_title_too_long({ max: String(error.params['max'] ?? 120) });
    case 'error.title_invalid':
      return m.error_title_invalid();
    case 'error.restore_in_use':
      return m.error_restore_in_use();
    case 'error.restore_running':
      return m.error_restore_running();
    case 'error.export_running':
      return m.error_export_running();
    case 'error.reading_changed':
      return m.error_reading_changed();
    case 'error.reading_empty':
      return m.error_reading_empty();
    case 'error.reading_no_text':
      return m.error_reading_no_text();
    default:
      return m.error_generic();
  }
}

/** Why the last download of the reading model ended without it (`no_model.error`). */
export function modelErrorText(error: ApiError, locale: Locale): string {
  const size = (name: string) => formatBytes(Number(error.params?.[name] ?? 0), locale);
  switch (error.msg_key) {
    case 'error.model_network':
      return m.error_model_network();
    case 'error.model_space':
      return m.error_model_space({ needed: size('needed'), free: size('free') });
    case 'error.model_hash':
      return m.error_model_hash();
    case 'error.model_write':
      return m.error_model_write();
    default:
      return m.typeset_model_failed();
  }
}

/** The same checks as the core's `checkTitle`, so a mistake shows before any call. */
export function titleError(title: string, max = 120): string | undefined {
  const trimmed = title.trim();
  if (trimmed === '') return m.error_title_empty();
  if ([...trimmed].length > max) return m.error_title_too_long({ max: String(max) });
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f]/.test(trimmed)) return m.error_title_invalid();
  return undefined;
}
