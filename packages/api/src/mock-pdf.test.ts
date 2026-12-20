// The mock's side of "Datei wählen" (`pdf.choose`), the drag events of the window and the PDFs
// of the import's states (docs/screens/pdf-import.md).

import { describe, expect, it } from 'vitest';
import { BackendError } from './backend';
import { brokenPdf, encryptedPdf, slidePdf } from './demo-pdf';
import { MockBackend } from './mock';
import type { ApiEvent } from './model';

const latin1 = (bytes: Uint8Array) => new TextDecoder('latin1').decode(bytes);

/** The object offsets of a PDF's xref table, checked against where the objects start. */
function xrefMatches(bytes: Uint8Array): boolean {
  const text = latin1(bytes);
  const start = Number(/startxref\n(\d+)/.exec(text)?.[1]);
  const table = text.slice(start).split('\n');
  const count = Number(table[1]?.split(' ')[1]);
  for (let i = 1; i < count; i++) {
    const offset = Number(table[2 + i]?.slice(0, 10));
    if (!text.startsWith(`${i} 0 obj`, offset)) return false;
  }
  return table[0] === 'xref';
}

describe('the demo PDFs', () => {
  it('are PDFs whose cross-reference table points at their objects', () => {
    for (const pdf of [slidePdf(3), slidePdf(2, { pad: 1024 }), slidePdf(1, { text: false })]) {
      expect(latin1(pdf.slice(0, 5))).toBe('%PDF-');
      expect(xrefMatches(pdf)).toBe(true);
    }
    expect(latin1(encryptedPdf())).toContain('/Encrypt');
    expect(latin1(brokenPdf())).toMatch(/^%PDF-/);
  });

  it('carry one page object per slide and their text', () => {
    const text = latin1(slidePdf(4, { title: 'Graphen' }));
    expect(text.match(/\/Type \/Page /g)).toHaveLength(4);
    expect(text).toContain('(Graphen 4)');
    expect(latin1(slidePdf(2, { text: false }))).not.toContain(' Tj');
  });
});

describe('pdf.choose', () => {
  it('grants the chosen deck to the caller, and the grant reads like a drop', async () => {
    const api = new MockBackend();
    const events: ApiEvent[] = [];
    api.events([{ topic: 'files' }], (e) => events.push(e));
    const chosen = await api.call('pdf.choose', {});
    if (chosen.chosen !== 'file') throw new Error('a file was chosen');
    expect(chosen.name).toBe('Folien_VL3.pdf');
    const info = await api.call('pdf.file', { token: chosen.token });
    expect(info.name).toBe('Folien_VL3.pdf');
    const head = await api.call('pdf.read', { token: chosen.token, offset: 0, len: 5 });
    expect(latin1(head)).toBe('%PDF-');
    await Promise.resolve();
    expect(events).toEqual([]);
  });

  it('answers what the next choice says: cancelled, or a given file', async () => {
    const api = new MockBackend();
    api.chooseNext('cancel');
    expect(await api.call('pdf.choose', {})).toEqual({ chosen: 'cancelled' });
    api.chooseNext({ name: 'Blatt 3.pdf', bytes: slidePdf(1) });
    const chosen = await api.call('pdf.choose', {});
    expect(chosen.chosen === 'file' && chosen.name).toBe('Blatt 3.pdf');
    // Then the scenario's file again.
    const next = await api.call('pdf.choose', {});
    expect(next.chosen === 'file' && next.name).toBe('Folien_VL3.pdf');
  });

  it('gives each error state its file', async () => {
    const error = async (api: MockBackend, run: (token: string) => Promise<unknown>) => {
      const chosen = await api.call('pdf.choose', {});
      if (chosen.chosen !== 'file') throw new Error('a file was chosen');
      return run(chosen.token).then(
        () => undefined,
        (e: unknown) => (e instanceof BackendError ? e : undefined),
      );
    };
    const large = new MockBackend({ scenario: 'pdf-large' });
    const tooLarge = await error(large, (token) => large.call('pdf.file', { token }));
    expect(tooLarge?.msgKey).toBe('error.pdf_too_large');
    expect(tooLarge?.params).toMatchObject({ size: 629_145_600, max: 268_435_456 });

    const notPdf = new MockBackend({ scenario: 'pdf-notpdf' });
    expect((await error(notPdf, (token) => notPdf.call('pdf.file', { token })))?.msgKey).toBe(
      'error.pdf_invalid',
    );

    const full = new MockBackend({ scenario: 'pdf-savefail' });
    const { session } = await full.call('session.open', {});
    const course = full.newId();
    const section = full.newId();
    await full.call('course.create', { session, id: course, section, title: 'Q' });
    const saveFailed = await error(full, (token) =>
      full.call('pdf.import', {
        session,
        course,
        section,
        new_lecture: false,
        token,
        pages: [{ w: 960, h: 540 }],
      }),
    );
    expect(saveFailed?.code).toBe('storage_full');
  });

  it('tells the window about files dragged over it', async () => {
    const api = new MockBackend();
    const events: ApiEvent[] = [];
    api.events([{ topic: 'files' }], (e) => events.push(e));
    api.hoverFiles(true);
    api.hoverFiles(false, 2);
    await Promise.resolve();
    expect(events).toEqual([
      { type: 'file_hover', window: 'main', over: true, dropped: 0 },
      { type: 'file_hover', window: 'main', over: false, dropped: 2 },
    ]);
  });
});
