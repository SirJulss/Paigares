import { BackendError, LIMITS } from '@paigares/api';
import { MockBackend } from '@paigares/api/mock';
import { PdfOpenError } from '@paigares/ink';
import { describe, expect, it } from 'vitest';
import { failureOf } from './pdf-import.svelte';
import { blobSource } from './slides';

const error = (code: string, key: string, params: Record<string, number> = {}) =>
  new BackendError({ code: code as never, msg_key: key, params, retryable: false });

describe('the error card of an import', () => {
  it('names what pdf.js and the core reported', () => {
    expect(failureOf(new PdfOpenError('encrypted'))).toEqual({ kind: 'encrypted' });
    expect(failureOf(new PdfOpenError('unreadable'))).toEqual({ kind: 'unreadable' });
    expect(failureOf(error('bad_request', 'error.pdf_invalid'))).toEqual({ kind: 'not_pdf' });
    expect(
      failureOf(error('payload_too_large', 'error.pdf_too_large', { size: 600, max: 256 })),
    ).toEqual({ kind: 'too_large_size', size: 600, limit: 256 });
    expect(failureOf(error('payload_too_large', 'error.pdf_pages', { max: 2000 }))).toMatchObject({
      kind: 'too_large_pages',
      limit: 2000,
    });
    expect(failureOf(error('storage_full', 'error.storage_full'))).toEqual({ kind: 'save' });
    // Another window's import: not a broken file (review of 20 December 2026).
    expect(failureOf(error('conflict', 'error.pdf_import_running'))).toEqual({ kind: 'busy' });
    expect(failureOf(error('conflict', 'error.file_busy'))).toEqual({ kind: 'busy' });
  });

  // Review of PR 100, finding 17: the card said "save the PDF again in a PDF program" for a
  // grant that had expired, and "free up space" for any internal error.
  it('gives no advice that is untrue', () => {
    // The grant is gone or the file went away: the PDF itself may be fine.
    expect(failureOf(error('not_found', 'error.file_token'))).toEqual({ kind: 'expired' });
    expect(failureOf(error('not_found', 'error.pdf_unreadable'))).toEqual({ kind: 'expired' });
    // Only a full disk is helped by freeing space.
    expect(failureOf(error('storage_full', 'error.storage_full'))).toEqual({ kind: 'save' });
    expect(failureOf(error('internal', 'error.internal'))).toEqual({ kind: 'failed' });
    expect(failureOf(error('unavailable', 'error.unavailable'))).toEqual({ kind: 'failed' });
    expect(failureOf(error('conflict', 'error.in_trash'))).toEqual({ kind: 'failed' });
    expect(failureOf(new Error('anything else'))).toEqual({ kind: 'failed' });
    // Sizes pdf.js reported that the core does not take: this PDF cannot become pages.
    expect(failureOf(error('bad_request', 'error.pdf_page_size'))).toEqual({ kind: 'unreadable' });
  });
});

describe('the slides of the editor', () => {
  it('finds the size of a stored PDF from its ranges, also past one read', async () => {
    const mock = new MockBackend();
    const { session } = await mock.call('session.open', {});
    const course = mock.newId();
    const section = mock.newId();
    await mock.call('course.create', { session, id: course, section, title: 'Q' });
    for (const pad of [0, 3 * 1024 * 1024]) {
      // A small deck fits one read; one with 9 MiB of filler needs the search for its end.
      const bytes = mock.demoPdf(3, { pad } as never);
      const token = mock.dropPdf('Folien.pdf', bytes);
      const done = await mock.call('pdf.import', {
        session,
        course,
        section,
        new_lecture: false,
        token,
        pages: [1, 2, 3].map(() => ({ w: 960, h: 540 })),
      });
      const source = await blobSource(done.blob, mock);
      expect(source.size).toBe(bytes.length);
      expect(source.initial?.length).toBe(Math.min(bytes.length, LIMITS.blobReadMax));
      expect(await source.read(bytes.length - 5, 5)).toEqual(bytes.slice(-5));
    }
  });
});
