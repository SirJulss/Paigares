// The core answers with message keys (docs/api/test1.md §8); the UI says them in its language.
// Keys this UI does not know become the general message, which says what is safe.

import { BackendError, type ApiError, type ReaderFailure, type ReaderStatus } from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import { onAndroid } from './connect';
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
    case 'error.model_busy':
      return m.error_model_busy();
    case 'error.model_write':
      return m.error_model_write();
    default:
      return m.typeset_model_failed();
  }
}

/**
 * The program that runs the reading model, and the environment variable that names its path. They
 * are values of the messages and not words in them: in the UI's own words a server is always the
 * home server (glossary).
 */
const program = 'llama-server';
const variable = 'PAIGARES_LLAMA_SERVER';

/**
 * This device cannot read at all: it lacks the model or its program, and nobody can install them
 * here. Its reader says `no_model` like a new desktop's, but there is nothing to offer.
 */
export function cannotReadHere(reader: ReaderStatus | undefined): boolean {
  return onAndroid() && ['no_model', 'no_runtime', 'failing'].includes(reader?.state ?? '');
}

/**
 * The model is there, but the program that runs it is missing or keeps failing: what is wrong and
 * what to do. Only Einstellungen say this much; the Reinschrift panel leads there.
 */
export function readerProblemText(
  reader: Extract<ReaderStatus, { state: 'no_runtime' | 'failing' }>,
): string {
  if (reader.state === 'no_runtime') return m.reader_no_runtime({ program, variable });
  return m.reader_failing({ reason: failureText(reader.reason) });
}

/** A text in pieces, the names one types (the program and its variable) apart from the prose. */
export function readerTextParts(text: string): { text: string; name: boolean }[] {
  return text
    .split(new RegExp(`(${program}|${variable})`))
    .filter((part) => part !== '')
    .map((part) => ({ text: part, name: part === program || part === variable }));
}

function failureText(reason: ReaderFailure): string {
  switch (reason.kind) {
    case 'start':
      return m.reader_failure_start({ program });
    case 'exit':
      return m.reader_failure_exit({ program, code: String(reason.code) });
    case 'answer':
      return m.reader_failure_answer({ program });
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
