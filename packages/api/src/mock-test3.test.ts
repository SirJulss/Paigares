// The Test 3 part of the MockBackend: the Reinschrift panel, the reader and the export, on the
// demo data and in every scenario the screen specs name.

import { afterEach, describe, expect, it, vi } from 'vitest';
import { BackendError } from './backend';
import { demoBackend } from './demo';
import { IdGenerator } from './id';
import { MOCK_SCENARIOS, MockBackend, type MockScenario } from './mock';
import type { ApiEvent, Block, DocId, SectionId, SlideWanted } from './model';
import { encodeSyntheticStroke } from './stroke';
import { contentOf, differingSpan, segment, sourceOf } from './typeset-demo';
import { encodeInkBatch } from './wire';

const NOW = 1_765_584_000_000;
const ids = new IdGenerator();

/** The demo with the newest lecture of its first course: the one with readings to check. */
async function demo(scenario?: MockScenario, language: 'de' | 'en' = 'de') {
  const api = demoBackend(language, { now: () => NOW, ...(scenario ? { scenario } : {}) });
  const { session } = await api.call('session.open', {});
  const { courses } = await api.call('library.list', {});
  const course = courses[0];
  if (!course?.last_lecture) throw new Error('the demo has courses');
  const section = course.last_lecture.id;
  const doc = () => api.call('typeset.get', { course: course.id, section });
  return { api, session, course: course.id, section, doc };
}

async function rejects(p: Promise<unknown>): Promise<BackendError> {
  try {
    await p;
  } catch (e) {
    expect(e).toBeInstanceOf(BackendError);
    return e as BackendError;
  }
  throw new Error('expected a rejection');
}

const flush = () => new Promise((r) => setTimeout(r, 0));
const toCheck = (blocks: Block[]) =>
  blocks.filter(
    (b) => b.status === 'uncertain' || b.status === 'parse_error' || b.status === 'stale',
  );

afterEach(() => {
  vi.useRealTimers();
});

describe('typeset.get', () => {
  it('answers the lecture with its blocks in page order, linked to their strokes', async () => {
    const { api, course, section, doc } = await demo();
    const d = await doc();
    expect(d.course.title).toBe('Theoretische Informatik');
    expect(d.section).toMatchObject({ id: section, kind: 'lecture', number: 8 });
    expect(d.blocks.length).toBeGreaterThan(11);

    const { pages } = await api.call('page.list', { course, section });
    const numbers = d.blocks.map((b) => b.page_number);
    expect(numbers).toEqual([...numbers].sort((a, b) => a - b));
    expect(new Set(d.blocks.map((b) => b.key)).size).toBe(d.blocks.length);
    const seen = new Set<string>();
    for (const b of d.blocks) {
      expect(pages[b.page_number - 1]?.id).toBe(b.page);
      expect(b.strokes.length).toBeGreaterThan(0);
      expect(b.strokes).toEqual([...b.strokes].sort());
      expect(b.region).toMatch(/^[0-9a-f]{32}$/);
      expect(b.bbox.w).toBeGreaterThanOrEqual(0);
      for (const id of b.strokes) {
        expect(seen.has(id)).toBe(false);
        seen.add(id);
      }
    }
    // The automaton is a drawing: nothing reads it, it stays handwriting.
    const [drawing, ...others] = d.blocks.filter((b) => b.block_type === 'sketch');
    expect(others).toEqual([]);
    expect(drawing).toMatchObject({ status: 'confirmed', content: { kind: 'ink' }, alts: [] });
    // Every other status of a lecture someone reads is "read" or "uncertain" here.
    const read = d.blocks.filter((b) => b !== drawing);
    expect(new Set(read.map((b) => b.status))).toEqual(new Set(['read', 'uncertain']));
    for (const b of read) {
      expect(b.content.kind === 'math' || b.content.kind === 'text').toBe(true);
      expect(b.origin).toMatchObject({ model: 'qwen3-vl-2b-q4', corrected: false });
    }
  });

  it('has seven readings to check in the demo lecture, three of them the same', async () => {
    const { doc } = await demo();
    const uncertain = toCheck((await doc()).blocks);
    expect(uncertain).toHaveLength(7);
    for (const b of uncertain) {
      expect(b.status).toBe('uncertain');
      expect(b.tok_conf.some((c) => c < 80)).toBe(true);
      expect(b.alts.length).toBeGreaterThan(0);
      expect(b.alts.length).toBeLessThanOrEqual(3);
      expect(b.uncertain.length).toBe(1);
      const source = sourceOf(b.content);
      for (const span of b.uncertain) {
        expect(span.start).toBeLessThan(span.end);
        expect(span.end).toBeLessThanOrEqual(source.length);
      }
    }
    const same = uncertain.filter((b) => sourceOf(b.content) === '\\delta(q_0, 3) = q_0');
    expect(same).toHaveLength(3);
    expect(sourceOf(must(same[0]).content).slice(12, 13)).toBe('3');
    expect(must(same[0]).uncertain).toEqual([{ start: 12, end: 13 }]);
  });

  it('marks whole tokens, never half a word', async () => {
    for (const language of ['de', 'en'] as const) {
      const { doc } = await demo(undefined, language);
      const marked = toCheck((await doc()).blocks).map((b) => {
        const span = must(b.uncertain[0]);
        return sourceOf(b.content).slice(span.start, span.end);
      });
      expect(new Set(marked)).toEqual(
        new Set(['3', '*', 'n', ...(language === 'de' ? ['DEA', 'Länge'] : ['DFA', 'length'])]),
      );
    }
    expect(differingSpan('a + \\alpha', 'a + \\beta')).toEqual({ start: 4, end: 10 });
    expect(differingSpan('x', 'x')).toBeUndefined();
  });

  it('reads a drawing once the person says it is a formula, and refuses a text for it', async () => {
    const { api, session, doc } = await demo();
    const drawing = must((await doc()).blocks.find((b) => b.block_type === 'sketch'));
    const at = { session, page: drawing.page, anchor: must(drawing.strokes[0]) };
    expect((await rejects(api.call('reading.correct', { ...at, text: 'x' }))).code).toBe(
      'conflict',
    );
    await api.call('reading.set_type', { ...at, block_type: 'math' });
    const now = must((await doc()).blocks.find((b) => b.strokes[0] === at.anchor));
    expect(now).toMatchObject({ block_type: 'math', status: 'read', content: { kind: 'math' } });
    await api.call('reading.correct', { ...at, text: 'x' });
  });

  it('refuses an empty correction', async () => {
    const { api, session, doc } = await demo();
    const b = must(toCheck((await doc()).blocks)[0]);
    const error = await rejects(
      api.call('reading.correct', {
        session,
        page: b.page,
        anchor: must(b.strokes[0]),
        text: ' \n',
      }),
    );
    expect(error.msgKey).toBe('error.reading_empty');
  });

  it('takes code as it is, and an escaped dollar as text', () => {
    expect(contentOf('code', 'echo $f and $g')).toEqual({
      kind: 'text',
      inlines: [{ kind: 'text', text: 'echo $f and $g' }],
    });
    expect(contentOf('paragraph', '5 \\$ and $x$')).toEqual({
      kind: 'text',
      inlines: [
        { kind: 'text', text: '5 \\$ and ' },
        { kind: 'math', tex: 'x' },
      ],
    });
    expect(contentOf('paragraph', 'costs 5$')).toEqual({
      kind: 'text',
      inlines: [{ kind: 'text', text: 'costs 5$' }],
    });
  });

  it('reads in the language of the demo and marks nothing in other lectures', async () => {
    const { api, course, doc } = await demo(undefined, 'en');
    expect((await doc()).blocks[0]?.content).toEqual({
      kind: 'text',
      inlines: [{ kind: 'text', text: 'Finite automata' }],
    });
    const { sections } = await api.call('course.get', { course });
    const other = must(sections.find((s) => s.number === 7));
    const d = await api.call('typeset.get', { course, section: other.id });
    expect(d.blocks.length).toBeGreaterThan(0);
    expect(toCheck(d.blocks)).toHaveLength(0);
    // A lecture without ink has no blocks: "Noch nichts zu lesen."
    const blank = must(sections.find((s) => s.number === 3));
    expect((await api.call('typeset.get', { course, section: blank.id })).blocks).toEqual([]);
  });

  it('shows a slide as a figure before the ink of its page', async () => {
    const api = new MockBackend({ now: () => NOW });
    const { session } = await api.call('session.open', {});
    const created = await api.call('course.create', {
      session,
      id: ids.next(),
      section: ids.next(),
      title: 'Analysis',
    });
    const token = api.dropPdf('folien.pdf', new TextEncoder().encode('%PDF-1.7 mock'));
    await api.call('pdf.import', {
      session,
      token,
      course: created.course,
      section: created.section,
      new_lecture: false,
      pages: [{ w: 960, h: 540 }],
    });
    const d = await api.call('typeset.get', { course: created.course, section: created.section });
    expect(d.blocks).toHaveLength(1);
    expect(d.blocks[0]).toMatchObject({
      key: `slide:${created.page}`,
      block_type: 'figure',
      status: 'confirmed',
      strokes: [],
      content: { kind: 'slide', background: { page: 1 } },
    });
  });
});

describe('corrections', () => {
  it('accepts an uncertain reading, with undo', async () => {
    const { api, session, course, section, doc } = await demo();
    const events: ApiEvent[] = [];
    api.events([{ topic: 'course', course }], (e) => events.push(e));
    const block = must(toCheck((await doc()).blocks)[0]);
    const shown = sourceOf(block.content);
    const applied = await api.call('reading.accept', {
      session,
      page: block.page,
      anchor: must(block.strokes[0]),
      text: shown,
    });
    expect(applied).toEqual({
      undo: { can_undo: true, can_redo: false },
      pages: [],
      in_trash: false,
    });
    await flush();
    expect(events).toContainEqual({
      type: 'readings_changed',
      course,
      section,
      page: block.page,
      session,
    });

    const after = must((await doc()).blocks.find((b) => b.key === block.key));
    expect(after.status).toBe('confirmed');
    expect(sourceOf(after.content)).toBe(shown);
    expect(after.uncertain).toEqual([]);
    expect(after.origin?.corrected).toBe(true);
    expect(toCheck((await doc()).blocks)).toHaveLength(6);

    const undone = await api.call('edit.undo', { session });
    expect(undone.applied).toBe(true);
    expect(undone.location).toMatchObject({ at: 'page', page: block.page });
    expect(toCheck((await doc()).blocks)).toHaveLength(7);
    await api.call('edit.redo', { session });
    expect(toCheck((await doc()).blocks)).toHaveLength(6);
  });

  it('corrects a reading and offers the same fix for the same wrong readings', async () => {
    const { api, session, doc } = await demo();
    const wrong = '\\delta(q_0, 3) = q_0';
    const right = '\\delta(q_0, \\varepsilon) = q_0';
    const same = (await doc()).blocks.filter((b) => sourceOf(b.content) === wrong);
    const block = must(same[0]);
    expect(block.alts[0]?.text).toBe(right);

    const corrected = await api.call('reading.correct', {
      session,
      page: block.page,
      anchor: must(block.strokes[0]),
      text: right,
    });
    expect(corrected).toEqual({ same_count: 2, undo: { can_undo: true, can_redo: false } });
    let after = must((await doc()).blocks.find((b) => b.key === block.key));
    expect(after).toMatchObject({
      status: 'confirmed',
      content: { kind: 'math', tex: right, display: true },
      tok_conf: [],
    });
    // The machine's reading comes first, and its other alternatives stay (as the core answers).
    expect(after.alts.map((a) => a.text)).toEqual([wrong, must(block.alts[1]).text]);

    // One tap, one undo step for all of them.
    const all = await api.call('reading.correct_same', {
      session,
      page: block.page,
      anchor: must(block.strokes[0]),
    });
    expect(all.count).toBe(2);
    let blocks = (await doc()).blocks;
    expect(blocks.filter((b) => sourceOf(b.content) === right)).toHaveLength(3);
    expect(toCheck(blocks)).toHaveLength(4);
    expect(
      (
        await api.call('reading.correct_same', {
          session,
          page: block.page,
          anchor: must(block.strokes[0]),
        })
      ).count,
    ).toBe(0);

    await api.call('edit.undo', { session });
    blocks = (await doc()).blocks;
    expect(blocks.filter((b) => sourceOf(b.content) === right)).toHaveLength(1);
    expect(toCheck(blocks)).toHaveLength(6);
    await api.call('edit.undo', { session });
    after = must((await doc()).blocks.find((b) => b.key === block.key));
    expect(after.status).toBe('uncertain');
    expect(sourceOf(after.content)).toBe(wrong);

    // A correction that changes nothing unusual offers nothing.
    const plain = must((await doc()).blocks.find((b) => b.status === 'read'));
    const again = await api.call('reading.correct', {
      session,
      page: plain.page,
      anchor: must(plain.strokes[0]),
      text: 'x',
    });
    expect(again.same_count).toBe(0);
  });

  it('decides several blocks in one undo step, all of them or none', async () => {
    const { api, session, doc } = await demo();
    const wrong = '\\delta(q_0, 3) = q_0';
    const shown = async () => {
      const blocks = (await doc()).blocks;
      return places.map((p) => must(blocks.find((b) => b.strokes.includes(p.anchor))));
    };
    const places = (await doc()).blocks
      .filter((b) => sourceOf(b.content) === wrong)
      .map((b) => ({ page: b.page, anchor: must(b.strokes[0]) }));
    expect(places).toHaveLength(3);
    const [first, ...others] = places as [(typeof places)[0], ...typeof places];

    await api.call('reading.accept', { session, ...first, text: wrong, others });
    expect((await shown()).map((b) => b.status)).toEqual(Array(3).fill('confirmed'));
    await api.call('edit.undo', { session });
    expect((await shown()).map((b) => b.status)).toEqual(Array(3).fill('uncertain'));

    const done = await api.call('reading.correct', { session, ...first, text: 'x', others });
    expect(done.same_count).toBe(0);
    expect((await shown()).map((b) => sourceOf(b.content))).toEqual(['x', 'x', 'x']);
    await api.call('edit.undo', { session });

    await api.call('reading.correct', { session, ...must(others[1]), text: 'y' });
    const e = await rejects(api.call('reading.accept', { session, ...first, text: wrong, others }));
    expect(e.msgKey).toBe('error.reading_changed');
    expect((await shown()).map((b) => b.status)).toEqual(['uncertain', 'uncertain', 'confirmed']);
  });

  it('reads a block as another type', async () => {
    const { api, session, doc } = await demo();
    const block = must((await doc()).blocks.find((b) => b.block_type === 'math'));
    const tex = sourceOf(block.content);
    await api.call('reading.set_type', {
      session,
      page: block.page,
      anchor: must(block.strokes[0]),
      block_type: 'code',
    });
    const after = must((await doc()).blocks.find((b) => b.strokes[0] === block.strokes[0]));
    expect(after.block_type).toBe('code');
    expect(after.key).not.toBe(block.key);
    expect(after.content).toEqual({ kind: 'text', inlines: [{ kind: 'text', text: tex }] });
    await api.call('edit.undo', { session });
    expect(must((await doc()).blocks.find((b) => b.key === block.key)).block_type).toBe('math');
  });

  it('rejects what the contract rejects', async () => {
    const { api, session, doc } = await demo();
    const block = must((await doc()).blocks[0]);
    const text = sourceOf(block.content);
    const base = { session, page: block.page, anchor: must(block.strokes[0]), text };
    let e = await rejects(api.call('reading.accept', { ...base, anchor: ids.next() }));
    expect([e.code, e.msgKey]).toEqual(['not_found', 'error.block_not_found']);
    e = await rejects(api.call('reading.accept', { ...base, page: ids.next() }));
    expect([e.code, e.msgKey]).toEqual(['not_found', 'error.page_not_found']);
    e = await rejects(api.call('reading.correct', { ...base, text: 'x'.repeat(16 * 1024 + 1) }));
    expect([e.code, e.msgKey]).toEqual(['bad_request', 'error.reading_too_long']);
    e = await rejects(api.call('reading.accept', { ...base, session: ids.next() }));
    expect(e.msgKey).toBe('error.session_unknown');
    expect(await api.call('reading.retry', { page: block.page })).toBeNull();
    expect(await api.call('reading.retry', { page: block.page, anchor: base.anchor })).toBeNull();
    e = await rejects(api.call('reading.retry', { page: block.page, anchor: ids.next() }));
    expect(e.msgKey).toBe('error.block_not_found');
  });

  // Review of PR 100: an empty source was saved as confirmed, and a correction of a drawing was
  // taken and never shown.
  it('takes no empty text, and no text for a drawing', async () => {
    const { api, session, doc } = await demo();
    const block = must((await doc()).blocks[0]);
    const base = { session, page: block.page, anchor: must(block.strokes[0]) };
    const now = async () =>
      must((await doc()).blocks.find((b) => b.strokes[0] === block.strokes[0]));
    for (const text of ['', ' \n', '$$', '$ $']) {
      const e = await rejects(api.call('reading.correct', { ...base, text }));
      expect([e.code, e.msgKey]).toEqual(['bad_request', 'error.reading_empty']);
    }
    expect(await now()).toEqual(block);
    for (const block_type of ['sketch', 'rule'] as const) {
      await api.call('reading.set_type', { ...base, block_type });
      expect(await now()).toMatchObject({ status: 'confirmed', content: { kind: 'ink' } });
      for (const op of ['reading.correct', 'reading.accept'] as const) {
        const e = await rejects(api.call(op, { ...base, text: 'x' }));
        expect([e.code, e.msgKey]).toEqual(['conflict', 'error.reading_no_text']);
      }
    }
    await api.call('reading.set_type', { ...base, block_type: 'paragraph' });
    await api.call('reading.correct', { ...base, text: 'x' });
    expect(sourceOf((await now()).content)).toBe('x');
  });

  // Review of PR 49: Übernehmen confirmed whatever the block showed when the command ran,
  // also a reading the person had not seen yet.
  it('confirms only the text the person saw', async () => {
    const { api, session, doc } = await demo();
    const block = must(toCheck((await doc()).blocks)[0]);
    const anchor = must(block.strokes[0]);
    const shown = sourceOf(block.content);
    const e = await rejects(
      api.call('reading.accept', { session, page: block.page, anchor, text: `${shown} + 1` }),
    );
    expect([e.code, e.msgKey]).toEqual(['conflict', 'error.reading_changed']);
    expect(must((await doc()).blocks.find((b) => b.key === block.key)).status).toBe('uncertain');
    expect((await api.call('edit.undo', { session })).applied).toBe(false);
    await api.call('reading.accept', { session, page: block.page, anchor, text: shown });
    expect(must((await doc()).blocks.find((b) => b.key === block.key)).status).toBe('confirmed');
  });

  // Review of PR 49: Übernehmen and the same fix dropped an earlier "Lesen als…".
  it('keeps the type of a block through Übernehmen and the same fix', async () => {
    const { api, session, doc } = await demo();
    const wrong = '\\delta(q_0, 3) = q_0';
    const [first, second] = (await doc()).blocks.filter((b) => sourceOf(b.content) === wrong);
    const a = must(first);
    const b = must(second);
    for (const block of [a, b]) {
      await api.call('reading.set_type', {
        session,
        page: block.page,
        anchor: must(block.strokes[0]),
        block_type: 'code',
      });
    }
    const typed = (stroke: string) => async () =>
      must((await doc()).blocks.find((x) => x.strokes[0] === stroke));
    const blockA = typed(must(a.strokes[0]));
    const blockB = typed(must(b.strokes[0]));
    expect((await blockA()).block_type).toBe('code');
    await api.call('reading.accept', {
      session,
      page: a.page,
      anchor: must(a.strokes[0]),
      text: sourceOf((await blockA()).content),
    });
    expect(await blockA()).toMatchObject({ block_type: 'code', status: 'confirmed' });
    // A correction of the first, then the same fix: the second keeps its type too.
    await api.call('reading.correct', {
      session,
      page: a.page,
      anchor: must(a.strokes[0]),
      text: 'fixed',
    });
    const same = await api.call('reading.correct_same', {
      session,
      page: a.page,
      anchor: must(a.strokes[0]),
    });
    expect(same.count).toBeGreaterThan(0);
    expect(await blockB()).toMatchObject({ block_type: 'code', status: 'confirmed' });
    expect(sourceOf((await blockB()).content)).toBe('fixed');
  });

  // Review of PR 49: a correction on ink that changed afterwards counted as checked.
  it('marks a correction stale when the ink of its block changes', async () => {
    let now = NOW;
    const api = new MockBackend({ now: () => now });
    const { session } = await api.call('session.open', {});
    const c = await api.call('course.create', {
      session,
      id: ids.next(),
      section: ids.next(),
      title: 'Logik',
    });
    const write = (x: number) =>
      api.call('ink.add', {
        session,
        page: c.page,
        payload: encodeInkBatch({
          page: c.page,
          rev: 0,
          records: [
            {
              id: ids.next(),
              stroke: encodeSyntheticStroke({
                tool: 'fountain',
                colour: 0,
                width: 240,
                t0: NOW,
                dur: 100,
                points: [
                  [x, 100],
                  [x + 60, 108],
                ],
              }),
            },
          ],
        }),
      });
    const get = async () =>
      (await api.call('typeset.get', { course: c.course, section: c.section })).blocks;
    await write(100);
    const block = must((await get())[0]);
    const anchor = must(block.strokes[0]);
    await api.call('reading.correct', { session, page: c.page, anchor, text: 'a + b' });
    expect((await get()).map((b) => b.status)).toEqual(['confirmed']);
    const info = () => api.call('export.info', { course: c.course, section: c.section });
    expect((await info()).unchecked).toBe(0);

    // The person writes "+ c" behind it on the same line.
    now += 60_000;
    await write(200);
    const after = must((await get())[0]);
    expect(after.strokes).toHaveLength(2);
    expect(after.status).toBe('stale');
    expect(sourceOf(after.content)).toBe('a + b');
    expect(after.origin?.corrected).toBe(true);
    expect((await info()).unchecked).toBe(1);
    // Confirming what is shown, or correcting it, settles it for the ink as it is now.
    await api.call('reading.accept', { session, page: c.page, anchor, text: 'a + b' });
    expect((await get()).map((b) => b.status)).toEqual(['confirmed']);
    expect((await info()).unchecked).toBe(0);
  });
});

describe('the reader', () => {
  it('is ready by default and off when the setting says so', async () => {
    const { api, course, doc } = await demo();
    expect(await api.call('reader.status', {})).toEqual({
      state: 'ready',
      model: 'qwen3-vl-2b-q4',
      server: false,
    });
    // Review of PR 49: the setting changed the reader's state without an event.
    const events: ApiEvent[] = [];
    api.events([{ topic: 'reader' }, { topic: 'course', course }], (e) => events.push(e));
    await flush();
    const prefs = await api.call('prefs.set', { reader: 'off' });
    expect(prefs.reader).toBe('off');
    await flush();
    expect(events).toContainEqual({ type: 'reader_changed', status: { state: 'off' } });
    expect(events.some((e) => e.type === 'readings_changed')).toBe(true);
    events.length = 0;
    // A setting that leaves the reader as it is says nothing.
    await api.call('prefs.set', { handedness: 'left' });
    await flush();
    expect(events).toEqual([]);
    expect(await api.call('reader.status', {})).toEqual({ state: 'off' });
    // The drawing waits for nobody: it is no block to read.
    expect(new Set((await doc()).blocks.map((b) => b.status))).toEqual(
      new Set(['unread', 'confirmed']),
    );
  });

  it.each([
    ['no-reader', { state: 'off' }],
    ['no-model', { state: 'no_model', model: 'qwen3-vl-2b-q4', size: 1_552_463_168 }],
    ['no-runtime', { state: 'no_runtime' }],
    ['reader-failing', { state: 'failing', reason: { kind: 'exit', code: 127 } }],
    ['reader-offline', { state: 'offline' }],
  ] as const)('%s: the blocks wait as ink', async (scenario, status) => {
    const { api, session, doc } = await demo(scenario);
    expect(await api.call('reader.status', {})).toEqual(status);
    const blocks = (await doc()).blocks;
    expect(blocks.length).toBeGreaterThan(0);
    for (const b of blocks) {
      expect(b.status).toBe(b.block_type === 'sketch' ? 'confirmed' : 'unread');
      expect(b.content).toEqual({ kind: 'ink' });
      expect(b.origin).toBeUndefined();
    }
    // Nothing to confirm on a block nobody read.
    const block = must(blocks[0]);
    const e = await rejects(
      api.call('reading.accept', {
        session,
        page: block.page,
        anchor: must(block.strokes[0]),
        text: 'x',
      }),
    );
    expect([e.code, e.msgKey]).toEqual(['conflict', 'error.reading_missing']);
    // The person can still type the LaTeX themselves.
    await api.call('reading.correct', {
      session,
      page: block.page,
      anchor: must(block.strokes[0]),
      text: 'a^2 + b^2',
    });
    expect((await doc()).blocks[0]).toMatchObject({ status: 'confirmed' });
  });

  it('no-model: the download brings the reader, and the lecture hears of it', async () => {
    vi.useFakeTimers();
    const { api, course, doc } = await demo('no-model');
    const events: ApiEvent[] = [];
    api.events([{ topic: 'reader' }, { topic: 'course', course }], (e) => events.push(e));
    await vi.advanceTimersByTimeAsync(0);
    expect(await api.call('reader.download', {})).toBeNull();
    expect(await api.call('reader.status', {})).toMatchObject({ state: 'downloading', done: 0 });
    await vi.advanceTimersByTimeAsync(5000);
    const states = events.flatMap((e) => (e.type === 'reader_changed' ? [e.status.state] : []));
    expect(states).toEqual(['downloading', 'downloading', 'downloading', 'downloading', 'ready']);
    expect(events.some((e) => e.type === 'readings_changed')).toBe(true);
    expect(await api.call('reader.status', {})).toMatchObject({ state: 'ready' });
    expect((await doc()).blocks.every((b) => b.status !== 'unread')).toBe(true);
    // With a reader there is nothing to download.
    expect(await api.call('reader.download', {})).toBeNull();
    expect(await api.call('reader.status', {})).toMatchObject({ state: 'ready' });
  });

  it('model-fail: the reason shows, and asked again the download goes on', async () => {
    vi.useFakeTimers();
    const { api } = await demo('model-fail');
    const steps: unknown[] = [];
    api.events([{ topic: 'reader' }], (e) => {
      if (e.type === 'reader_changed') steps.push(e.status);
    });
    const size = 1_552_463_168;
    const base = { model: 'qwen3-vl-2b-q4', size };
    await api.call('reader.download', {});
    await vi.advanceTimersByTimeAsync(5000);
    const error = { code: 'unavailable', msg_key: 'error.model_network', retryable: true };
    const broken = { state: 'no_model', ...base, error: expect.objectContaining(error) };
    expect(steps).toEqual([
      { state: 'downloading', ...base, done: 0 },
      { state: 'downloading', ...base, done: size / 4 },
      { state: 'downloading', ...base, done: size / 2 },
      broken,
    ]);
    expect(await api.call('reader.status', {})).toEqual(broken);
    await api.call('reader.download', {});
    expect(await api.call('reader.status', {})).toEqual({
      state: 'downloading',
      ...base,
      done: size / 2,
    });
    await vi.advanceTimersByTimeAsync(5000);
    expect(await api.call('reader.status', {})).toMatchObject({ state: 'ready' });
  });

  it('no-model: "Aus" ends the download, and what is there stays', async () => {
    vi.useFakeTimers();
    const { api } = await demo('no-model');
    await api.call('reader.download', {});
    await vi.advanceTimersByTimeAsync(600);
    await api.call('prefs.set', { reader: 'off' });
    expect(await api.call('reader.status', {})).toEqual({ state: 'off' });
    await vi.advanceTimersByTimeAsync(5000);
    await api.call('prefs.set', { reader: 'auto' });
    const status = await api.call('reader.status', {});
    expect(status).toEqual({ state: 'no_model', model: 'qwen3-vl-2b-q4', size: 1_552_463_168 });
    await api.call('reader.download', {});
    expect(await api.call('reader.status', {})).toMatchObject({ done: 1_552_463_168 / 4 });
  });

  // Issue 122: a missing or broken program looked like the choice "Aus".
  it('reader-failing: tried again, the reader works, and the lecture hears of it', async () => {
    const { api, course, doc } = await demo('reader-failing');
    const events: ApiEvent[] = [];
    api.events([{ topic: 'reader' }, { topic: 'course', course }], (e) => events.push(e));
    await flush();
    expect(await api.call('reader.retry', {})).toBeNull();
    await flush();
    const states = events.flatMap((e) => (e.type === 'reader_changed' ? [e.status.state] : []));
    expect(states).toEqual(['ready']);
    expect(events.some((e) => e.type === 'readings_changed')).toBe(true);
    expect((await doc()).blocks.every((b) => b.status !== 'unread')).toBe(true);
  });

  it.each(['no-runtime', 'no-model', 'no-reader'] as const)(
    '%s: trying again changes nothing',
    async (scenario) => {
      const { api } = await demo(scenario);
      const before = await api.call('reader.status', {});
      expect(await api.call('reader.retry', {})).toBeNull();
      expect(await api.call('reader.status', {})).toEqual(before);
    },
  );

  it('reads new ink after a moment, while somebody watches the lecture', async () => {
    vi.useFakeTimers();
    let now = NOW;
    const api = new MockBackend({ now: () => now });
    const { session } = await api.call('session.open', {});
    const c = await api.call('course.create', {
      session,
      id: ids.next(),
      section: ids.next(),
      title: 'Logik',
    });
    const events: ApiEvent[] = [];
    api.events([{ topic: 'course', course: c.course }], (e) => events.push(e));
    const stroke = encodeSyntheticStroke({
      tool: 'fountain',
      colour: 0,
      width: 240,
      t0: NOW,
      dur: 100,
      points: [
        [100, 100],
        [180, 110],
      ],
    });
    await api.call('ink.add', {
      session,
      page: c.page,
      payload: encodeInkBatch({ page: c.page, rev: 0, records: [{ id: ids.next(), stroke }] }),
    });
    const get = () => api.call('typeset.get', { course: c.course, section: c.section });
    expect((await get()).blocks.map((b) => [b.status, b.content.kind])).toEqual([
      ['reading', 'ink'],
    ]);
    now += 1600;
    await vi.advanceTimersByTimeAsync(1600);
    expect(events).toContainEqual({
      type: 'readings_changed',
      course: c.course,
      section: c.section,
      page: c.page,
    });
    expect((await get()).blocks.map((b) => b.status)).toEqual(['read']);
  });
});

describe('scenarios of the panel', () => {
  it('latex-invalid: the first block to check cannot be typeset', async () => {
    const { doc } = await demo('latex-invalid');
    const check = toCheck((await doc()).blocks);
    expect(check).toHaveLength(7);
    expect(check.map((b) => b.status)).toEqual([
      'parse_error',
      ...Array.from({ length: 6 }, () => 'uncertain'),
    ]);
    expect(must(check[0]).content).toEqual({
      kind: 'math',
      tex: '\\frac{n(n+1)}{2',
      display: true,
    });
  });

  it('typeset-fail: the document cannot be shown, everything else works', async () => {
    const { api, course, section, doc } = await demo('typeset-fail');
    const e = await rejects(doc());
    expect([e.code, e.retryable]).toEqual(['internal', true]);
    expect((await api.call('page.list', { course, section })).pages.length).toBe(3);
  });

  it('knows every scenario the specs name', () => {
    expect([...MOCK_SCENARIOS].sort()).toEqual([
      'export',
      'export-typesetfail',
      'export-writefail',
      'latex-invalid',
      'model-fail',
      'no-download',
      'no-model',
      'no-reader',
      'no-runtime',
      'pdf',
      'pdf-corrupt',
      'pdf-encrypted',
      'pdf-large',
      'pdf-notext',
      'pdf-notpdf',
      'pdf-savefail',
      'reader-failing',
      'reader-offline',
      'typeset-fail',
    ]);
  });
});

describe('export', () => {
  async function chosen(
    api: MockBackend,
    format: 'study_pdf' | 'ink_pdf' | 'png' | 'tex_zip',
    pages: number,
    name = 'Theoretische Informatik, Vorlesung 8',
  ) {
    const choice = await api.call('export.choose', { format, pages, name });
    if (choice.choice !== 'target') throw new Error('the mock never cancels');
    return choice;
  }

  /** Runs an export of all pages to its end and answers its events. */
  async function run(scenario: MockScenario | undefined, format: 'study_pdf' | 'ink_pdf' | 'png') {
    vi.useFakeTimers();
    const { api, course, section } = await demo(scenario);
    const info = await api.call('export.info', { course, section });
    const pages = info.pages.map((p) => p.id);
    const events: ApiEvent[] = [];
    api.events([{ topic: 'exports' }], (e) => events.push(e));
    await vi.advanceTimersByTimeAsync(0);
    const { target, name } = await chosen(api, format, pages.length);
    const { job } = await api.call('export.run', { course, section, pages, format, target });
    await vi.advanceTimersByTimeAsync(10_000);
    return { api, course, section, pages, events, job, name };
  }

  it('says what a lecture offers', async () => {
    const { api, course, section } = await demo();
    const info = await api.call('export.info', { course, section });
    expect(info.course_title).toBe('Theoretische Informatik');
    expect(info.section).toMatchObject({ kind: 'lecture', number: 8 });
    expect(info.paper).toEqual({ pattern: 'grid', format: 'a4' });
    expect(info.pages).toEqual((await api.call('page.list', { course, section })).pages);
    expect(info.unchecked).toBe(7);
  });

  it('names the file by format and page count', async () => {
    const { api } = await demo();
    expect(await chosen(api, 'study_pdf', 3)).toEqual({
      choice: 'target',
      target: { kind: 'memory', name: 'Theoretische Informatik, Vorlesung 8.pdf' },
      name: 'Theoretische Informatik, Vorlesung 8.pdf',
    });
    expect((await chosen(api, 'png', 1)).name).toMatch(/\.png$/);
    expect((await chosen(api, 'png', 3)).name).toMatch(/\.zip$/);
    expect((await chosen(api, 'tex_zip', 3)).name).toMatch(/\.zip$/);
    expect((await chosen(api, 'ink_pdf', 1, ' a/b:c ')).name).toBe('a-b-c.pdf');
    const e = await rejects(api.call('export.choose', { format: 'png', pages: 1, name: '  ' }));
    expect([e.code, e.msgKey]).toEqual(['bad_request', 'error.export_name']);
  });

  it('reports each page, then the file, which can be read', async () => {
    const { api, events, job, name, pages } = await run(undefined, 'ink_pdf');
    expect(events.slice(0, -1)).toEqual(
      pages.map((_, i) => ({ type: 'export_progress', job, done: i + 1, total: pages.length })),
    );
    const done = must(events.at(-1));
    expect(done).toMatchObject({
      type: 'export_done',
      job,
      format: 'ink_pdf',
      name,
      pages: pages.length,
      skipped: [],
    });
    const bytes = await api.call('export.read', { job, offset: 0, len: 1 << 20 });
    expect(done.type === 'export_done' && done.size).toBe(bytes.length);
    expect(new TextDecoder().decode(bytes)).toContain(name);
    expect((await api.call('export.read', { job, offset: bytes.length, len: 10 })).length).toBe(0);
    const e = await rejects(api.call('export.read', { job: ids.next(), offset: 0, len: 10 }));
    expect([e.code, e.msgKey]).toEqual(['not_found', 'error.export_not_found']);
  });

  it('export: takes long enough for the progress card, and can be cancelled', async () => {
    vi.useFakeTimers();
    const { api, course, section } = await demo('export');
    const pages = (await api.call('export.info', { course, section })).pages.map((p) => p.id);
    const events: ApiEvent[] = [];
    api.events([{ topic: 'exports' }], (e) => events.push(e));
    await vi.advanceTimersByTimeAsync(0);
    const { target } = await chosen(api, 'png', pages.length);
    const args = { course, section, pages, format: 'png', target } as const;
    const { job } = await api.call('export.run', args);
    await vi.advanceTimersByTimeAsync(300);
    expect(events).toEqual([{ type: 'export_progress', job, done: 1, total: 3 }]);
    // One export at a time.
    const busy = await rejects(api.call('export.run', args));
    expect([busy.code, busy.msgKey]).toEqual(['conflict', 'error.export_running']);

    expect(await api.call('export.cancel', { job })).toBeNull();
    await vi.advanceTimersByTimeAsync(5000);
    expect(events.at(-1)).toMatchObject({ type: 'export_failed', job, reason: 'cancelled' });
    expect(events.some((e) => e.type === 'export_done')).toBe(false);
    await rejects(api.call('export.read', { job, offset: 0, len: 10 }));
    // Cancelling again, or something unknown, changes nothing.
    expect(await api.call('export.cancel', { job })).toBeNull();
    // And the next export runs.
    const next = await api.call('export.run', args);
    await vi.advanceTimersByTimeAsync(5000);
    expect(events.at(-1)).toMatchObject({ type: 'export_done', job: next.job });
  });

  it('export-writefail: the file cannot be saved', async () => {
    const { events, job } = await run('export-writefail', 'ink_pdf');
    expect(events.at(-1)).toMatchObject({ type: 'export_failed', job, reason: 'write' });
  });

  it('export-typesetfail: the study PDF fails, the handwriting PDF works', async () => {
    const study = await run('export-typesetfail', 'study_pdf');
    expect(study.events).toHaveLength(1);
    expect(study.events[0]).toMatchObject({
      type: 'export_failed',
      job: study.job,
      format: 'study_pdf',
      reason: 'typeset',
    });
    vi.useRealTimers();
    const ink = await run('export-typesetfail', 'ink_pdf');
    expect(ink.events.at(-1)).toMatchObject({ type: 'export_done', format: 'ink_pdf' });
  });

  describe('of slides (docs/api/test3.md §3)', () => {
    /** A lecture of slides of these sizes; its export not started. */
    async function slides(sizes: { w: number; h: number }[], listen = true) {
      const api = new MockBackend({ now: () => NOW });
      const { session } = await api.call('session.open', {});
      const course = ids.next() as DocId;
      const section = ids.next() as SectionId;
      await api.call('course.create', { session, id: course, section, title: 'Folien' });
      const token = api.dropPdf('Folien.pdf', api.demoPdf(sizes.length));
      await api.call('pdf.import', {
        session,
        course,
        section,
        token,
        pages: sizes,
        new_lecture: false,
      } as never);
      const pages = (await api.call('page.list', { course, section })).pages.map((p) => p.id);
      const events: ApiEvent[] = [];
      if (listen) api.events([{ topic: 'exports' }], (e) => events.push(e));
      vi.useFakeTimers();
      const { target } = await chosen(api, 'ink_pdf', pages.length);
      const start = (which = pages) =>
        api.call('export.run', { course, section, pages: which, format: 'ink_pdf', target });
      return { api, pages, events, start };
    }
    /** The head of a PNG of this size: what the core looks at when a picture arrives. */
    function png(w: number, h: number): Uint8Array {
      const bytes = new Uint8Array(33);
      bytes.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]);
      new DataView(bytes.buffer).setUint32(16, w);
      new DataView(bytes.buffer).setUint32(20, h);
      return bytes;
    }
    /** The head of a JPEG of this size, with the application data a canvas writes before it. */
    function jpeg(w: number, h: number): Uint8Array {
      const size = [h >> 8, h & 255, w >> 8, w & 255];
      const parts = [3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1];
      return new Uint8Array(
        [
          [0xff, 0xd8, 0xff, 0xe0, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0],
          [0xff, 0xc0, 0, 17, 8, ...size, ...parts, 0xff, 0xd9],
        ].flat(),
      );
    }
    const wide = { w: 960, h: 540 };
    const asked = (events: ApiEvent[]): SlideWanted[] =>
      events.flatMap((e) => (e.type === 'export_slides' ? e.slides : []));

    it('asks for each slide once, in order, and draws the pages when all are there', async () => {
      const { api, events, start, pages } = await slides([wide, { w: 720, h: 540 }]);
      const { job } = await start();
      await vi.advanceTimersByTimeAsync(100);
      expect(events.map((e) => e.type)).toEqual(['export_slides']);
      const [a, b] = asked(events);
      expect(asked(events)).toEqual([
        { blob: a?.blob, page: 1, width: 1654, height: 930 },
        { blob: a?.blob, page: 2, width: 1654, height: 1241 },
      ]);
      const blob = must(a).blob;
      expect(await api.call('export.slide', { job, blob, page: 1, payload: png(1654, 930) })).toBe(
        null,
      );
      // Not one page is drawn before the last slide came.
      await vi.advanceTimersByTimeAsync(90_000);
      expect(events).toHaveLength(1);
      await api.call('export.slide', { job, blob, page: must(b).page, payload: jpeg(827, 620) });
      await vi.advanceTimersByTimeAsync(1000);
      expect(events.at(-1)).toMatchObject({
        type: 'export_done',
        pages: pages.length,
        skipped: [],
      });
    });

    it('names the pages whose slide is only a frame: empty, refused, or never answered', async () => {
      const { api, events, start } = await slides([wide, wide, wide, wide, wide, wide]);
      const { job } = await start();
      await vi.advanceTimersByTimeAsync(100);
      const blob = must(asked(events)[0]).blob;
      const answer = (page: number, payload: Uint8Array, of = job) =>
        api.call('export.slide', { job: of, blob, page, payload });
      await answer(1, png(1654, 930));
      await answer(2, new Uint8Array(0));
      const refused = [
        await rejects(answer(1, png(1654, 930))),
        await rejects(answer(9, png(1654, 930))),
        await rejects(answer(3, png(1654, 1654))),
        await rejects(answer(5, jpeg(1654, 1654))),
        await rejects(answer(6, new TextEncoder().encode('GIF89a'))),
      ];
      expect(refused.map((e) => [e.code, e.msgKey, e.params['reason']])).toEqual([
        ['bad_request', 'error.export_slide', 'not_wanted'],
        ['bad_request', 'error.export_slide', 'not_wanted'],
        ['bad_request', 'error.export_slide', 'size'],
        ['bad_request', 'error.export_slide', 'size'],
        ['bad_request', 'error.export_slide', 'format'],
      ]);
      expect((await rejects(answer(4, png(1654, 930), ids.next()))).code).toBe('not_found');
      // Slide 4 never comes: 120 s after the last answer the job goes on without it.
      await vi.advanceTimersByTimeAsync(119_900);
      expect(events).toHaveLength(1);
      await vi.advanceTimersByTimeAsync(1000);
      const { pages } = events.at(-1) as { pages: number };
      const before = pages - 6;
      expect(events.at(-1)).toMatchObject({
        type: 'export_done',
        skipped: [2, 3, 4, 5, 6].map((page) => before + page),
      });
      expect((await rejects(answer(4, png(1654, 930)))).code).toBe('not_found');
    });

    it('waits for nobody when no window listens, and asks for no slide that is not chosen', async () => {
      const silent = await slides([wide], false);
      const { job } = await silent.start();
      await vi.advanceTimersByTimeAsync(500);
      expect(
        (await silent.api.call('export.read', { job, offset: 0, len: 10 })).length,
      ).toBeGreaterThan(0);
      vi.useRealTimers();

      const { events, start, pages } = await slides([wide, wide]);
      await start([must(pages.at(-1))]);
      await vi.advanceTimersByTimeAsync(100);
      expect(asked(events).map((s) => s.page)).toEqual([2]);
    });

    it('ends with Abbrechen while it waits', async () => {
      const { api, events, start } = await slides([wide, wide]);
      const { job } = await start();
      await vi.advanceTimersByTimeAsync(100);
      const blob = must(asked(events)[0]).blob;
      await api.call('export.cancel', { job });
      expect(
        (await rejects(api.call('export.slide', { job, blob, page: 1, payload: png(1654, 930) })))
          .code,
      ).toBe('not_found');
      await vi.advanceTimersByTimeAsync(200_000);
      expect(events.map((e) => e.type)).toEqual(['export_slides', 'export_failed']);
    });
  });

  it('checks the pages of an export', async () => {
    const { api, course, section } = await demo();
    const pages = (await api.call('export.info', { course, section })).pages.map((p) => p.id);
    const { target } = await chosen(api, 'png', 1);
    const base = { course, section, format: 'png', target } as const;
    let e = await rejects(api.call('export.run', { ...base, pages: [] }));
    expect([e.code, e.msgKey]).toEqual(['bad_request', 'error.export_no_pages']);
    e = await rejects(api.call('export.run', { ...base, pages: [ids.next()] }));
    expect([e.code, e.msgKey]).toEqual(['not_found', 'error.page_not_found']);
    e = await rejects(api.call('export.run', { ...base, pages: [must(pages[0]), must(pages[0])] }));
    expect(e.code).toBe('not_found');
    e = await rejects(
      api.call('export.run', { ...base, pages, target: { kind: 'file', token: 'ab'.repeat(16) } }),
    );
    expect([e.code, e.msgKey]).toEqual(['not_found', 'error.file_token']);
  });

  it('remembers the format, the panel and the reader as preferences', async () => {
    const api = new MockBackend();
    expect(await api.call('prefs.get', {})).toMatchObject({
      reader: 'auto',
      typeset_view: 'auto',
      export_format: 'study_pdf',
    });
    const prefs = await api.call('prefs.set', { export_format: 'png', typeset_view: 'full' });
    expect(prefs).toMatchObject({ reader: 'auto', typeset_view: 'full', export_format: 'png' });
  });
});

describe('the stand-in segmentation', () => {
  const box = (y: number, h = 10) => ({ x: 10, y, w: 100, h });
  it('cuts at blank bands and skips highlighter strokes', () => {
    const blocks = segment([
      { id: 'c', box: box(200), highlighter: false },
      { id: 'b', box: box(105), highlighter: false },
      { id: 'a', box: box(100), highlighter: false },
      { id: 'h', box: box(100, 300), highlighter: true },
    ]);
    expect(blocks.map((b) => b.strokes)).toEqual([['a', 'b'], ['c']]);
    expect(blocks[0]?.bbox).toEqual({ x: 10, y: 100, w: 100, h: 15 });
    expect(segment([])).toEqual([]);
  });
});

function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error('missing value');
  return value;
}

// Type-level: the ids of the contract are plain strings on the wire.
const _ids: [DocId, SectionId] = ['', ''];
void _ids;
