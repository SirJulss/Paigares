// The core answers with message keys (docs/api/test1.md §8); the UI says them in its language.
// Keys this UI does not know become the general message, which says what is safe.

import { BackendError } from '@paigares/api';
import { m } from '@paigares/i18n/messages';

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
    default:
      return m.error_generic();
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
