import { describe, expect, it } from 'vitest';
import { BackendError } from './backend';
import { demoBackend, DEMO_COURSES } from './demo';
import { OPS } from './generated/api';
import { firstPageId, IdGenerator } from './id';
import { MockBackend } from './mock';
import type { ApiEvent, Matrix } from './model';
import { encodeSyntheticStroke } from './stroke';
import { decodeInkBatch, encodeInkBatch, type InkRecord } from './wire';

/** The value, or a failed test when it is missing. */
function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error('missing value');
  return value;
}

const ids = new IdGenerator();

function stroke(y = 100): Uint8Array {
  return encodeSyntheticStroke({
    tool: 'fountain',
    colour: 0,
    width: 240,
    t0: 1_765_584_000_000,
    dur: 100,
    points: [
      [10, y],
      [50, y + 5],
    ],
  });
}

function batch(page: string, records: InkRecord[]): Uint8Array {
  return encodeInkBatch({ page, rev: 0, records });
}

/** The arguments of `course.create` with fresh ids from the UI's generator. */
function newCourse(session: string, title: string) {
  return { session, id: ids.next(), section: ids.next(), title };
}

async function setup() {
  let t = 1_765_584_000_000;
  const api = new MockBackend({ now: () => (t += 1000) });
  const { session } = await api.call('session.open', {});
  const created = await api.call('course.create', newCourse(session, '  Theoretische Informatik '));
  return { api, session, ...created };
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

describe('MockBackend', () => {
  it('handles every operation of the contract', () => {
    const api = new MockBackend() as unknown as { call: unknown };
    expect(typeof api.call).toBe('function');
    // The handler map is typed against OPS, so a missing handler fails `tsc`; this checks the
    // names at runtime as well.
    expect(Object.keys(OPS).length).toBe(62);
  });

  it('creates a course with Vorlesung 1 and its first page', async () => {
    const { api, course, section, page } = await setup();
    const lib = await api.call('library.list', {});
    expect(lib.courses).toHaveLength(1);
    expect(lib.courses[0]).toMatchObject({
      id: course,
      title: 'Theoretische Informatik',
      lectures: 1,
      last_lecture: { id: section, kind: 'lecture', number: 1 },
      paper: { pattern: 'grid', format: 'a4' },
    });
    const c = await api.call('course.get', { course });
    expect(c.sections).toEqual([
      expect.objectContaining({ id: section, number: 1, pages: 1, first_page: page }),
    ]);
    const pages = await api.call('page.list', { course, section });
    expect(pages.pages).toEqual([
      expect.objectContaining({ id: page, number: 1, strokes: 0, ink_bottom: 0 }),
    ]);
    // The first page is derived from the section, as in the core.
    expect(page).toBe(firstPageId(section));
  });

  it('treats a repeated create as a retry: same answer, no new step', async () => {
    const { api, session } = await setup();
    const args = newCourse(session, 'Analysis');
    const first = await api.call('course.create', args);
    const again = await api.call('course.create', args);
    expect(again).toEqual(first);
    expect((await api.call('library.list', {})).courses).toHaveLength(2);
    const clash = await rejects(api.call('course.create', { ...args, title: 'Lineare Algebra' }));
    expect(clash.msgKey).toBe('error.id_exists');

    const sec = { session, id: ids.next(), course: first.course };
    const two = await api.call('section.create', sec);
    expect(await api.call('section.create', sec)).toEqual(two);
    expect((await api.call('course.get', { course: first.course })).sections).toHaveLength(2);
    // One undo takes back the lecture, the next one the course: the retries added no steps.
    expect((await api.call('edit.undo', { session })).location).toEqual({
      at: 'course',
      course: first.course,
    });
    expect((await api.call('edit.undo', { session })).location).toEqual({ at: 'library' });
    expect((await api.call('library.list', {})).courses).toHaveLength(1);

    // A retried ink.add that changes nothing keeps redo.
    const { page } = await api.call('course.create', newCourse(session, 'Numerik'));
    const add = { session, page, payload: batch(page, [{ id: ids.next(), stroke: stroke() }]) };
    await api.call('ink.add', add);
    await api.call('edit.undo', { session });
    await api.call('edit.redo', { session });
    await api.call('edit.undo', { session });
    const r = await api.call('ink.add', { ...add, payload: batch(page, []) });
    expect(r.undo.can_redo).toBe(true);
  });

  it('checks titles like the core', async () => {
    const { api, session } = await setup();
    expect((await rejects(api.call('course.create', newCourse(session, '  ')))).msgKey).toBe(
      'error.title_empty',
    );
    const long = await rejects(api.call('course.create', newCourse(session, 'x'.repeat(121))));
    expect(long.code).toBe('bad_request');
    expect(long.msgKey).toBe('error.title_too_long');
    expect((await rejects(api.call('course.create', newCourse('nope', 'A')))).code).toBe(
      'not_found',
    );
  });

  it('numbers lectures after the highest one, counting the trash', async () => {
    const { api, session, course } = await setup();
    const two = await api.call('section.create', { session, id: ids.next(), course });
    expect(two.section.number).toBe(2);
    expect(two.page).toBe(firstPageId(two.section.id));
    await api.call('section.trash', { session, course, section: two.section.id });
    const again = await api.call('section.create', { session, id: ids.next(), course });
    expect(again.section.number).toBe(3);
    await api.call('trash.restore', {
      session,
      target: { kind: 'section', course, section: two.section.id },
    });
    expect((await api.call('course.get', { course })).sections.map((s) => s.number)).toEqual([
      1, 2, 3,
    ]);
  });

  it('adds ink, creates the next page with its first stroke, and reads it back', async () => {
    const { api, session, course, section, page } = await setup();
    const s1 = ids.next();
    const r = await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: s1, stroke: stroke() }]),
    });
    expect(r.pages).toEqual([{ page, rev: 1 }]);
    expect(r.undo).toEqual({ can_undo: true, can_redo: false });

    const next = ids.next();
    const s2 = ids.next();
    await api.call('ink.add', {
      session,
      page: next,
      new_page: { course, section },
      payload: batch(next, [{ id: s2, stroke: stroke(300) }]),
    });
    const pages = await api.call('page.list', { course, section });
    expect(pages.pages.map((p) => [p.id, p.number, p.strokes])).toEqual([
      [page, 1, 1],
      [next, 2, 1],
    ]);
    expect(pages.pages[1]?.ink_bottom).toBe(305);

    const ink = decodeInkBatch(await api.call('ink.page', { page }));
    expect(ink.rev).toBe(1);
    expect(ink.records.map((x) => x.id)).toEqual([s1]);
    expect(ink.records[0]?.author).toBeDefined();

    // A repeated add is harmless; another stroke under the same id is a conflict.
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: s1, stroke: stroke() }]),
    });
    const clash = await rejects(
      api.call('ink.add', { session, page, payload: batch(page, [{ id: s1, stroke: stroke(9) }]) }),
    );
    expect(clash.code).toBe('conflict');
    // Requests carry no author, and stroke ids are UUIDv7.
    const authored = await rejects(
      api.call('ink.add', {
        session,
        page,
        payload: batch(page, [{ id: ids.next(), stroke: stroke(), author: s1 }]),
      }),
    );
    expect(authored.params).toMatchObject({ reason: 'author', index: 0 });
    const v4 = await rejects(
      api.call('ink.add', {
        session,
        page,
        payload: batch(page, [{ id: '014D2PF2DBSQQG28T5CY4TQKFF', stroke: stroke() }]),
      }),
    );
    expect(v4.msgKey).toBe('error.stroke_invalid');
    expect(v4.params).toMatchObject({ reason: 'id', index: 0 });
    // A page that does not exist needs new_page.
    const missing = ids.next();
    expect(
      (await rejects(api.call('ink.add', { session, page: missing, payload: batch(missing, []) })))
        .code,
    ).toBe('not_found');
    // The batch must be for the page named in the arguments, and well-formed.
    const wrong = await rejects(
      api.call('ink.add', {
        session,
        page,
        payload: batch(next, [{ id: ids.next(), stroke: stroke() }]),
      }),
    );
    expect(wrong.msgKey).toBe('error.batch_invalid');
    const broken = await rejects(
      api.call('ink.add', { session, page, payload: new Uint8Array(3) }),
    );
    expect(broken.params).toMatchObject({ reason: 'truncated' });
  });

  it('erases, transforms, restyles and moves, each one undo step', async () => {
    const { api, session, course, section, page } = await setup();
    const [a, b, c] = [ids.next(), ids.next(), ids.next()];
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [
        { id: a, stroke: stroke(100) },
        { id: b, stroke: stroke(200) },
      ]),
    });
    await api.call('ink.erase', {
      session,
      page,
      remove: [a],
      parents: [a],
      payload: batch(page, [{ id: c, stroke: stroke(110) }]),
    });
    const m: Matrix = [2, 0, 0, 2, 0, 0];
    await api.call('ink.transform', { session, page, ids: [b], matrix: m });
    await api.call('ink.restyle', { session, page, ids: [b], colour: { ink: 'red' } });
    let ink = decodeInkBatch(await api.call('ink.page', { page }));
    const rb = ink.records.find((r) => r.id === b);
    expect(rb?.xf).toEqual(m);
    expect(rb?.style).toEqual({ colour: { code: 2 } });
    expect(ink.records.map((r) => r.id).sort()).toEqual([b, c].sort());

    // Move b to a second page: one step over two pages.
    const p2 = ids.next();
    await api.call('ink.add', {
      session,
      page: p2,
      new_page: { course, section },
      payload: batch(p2, [{ id: ids.next(), stroke: stroke() }]),
    });
    const moved = await api.call('ink.move_to_page', {
      session,
      from: page,
      to: p2,
      ids: [b],
      matrix: [1, 0, 0, 1, 0, -50],
    });
    expect(moved.pages.map((p) => p.page).sort()).toEqual([page, p2].sort());
    const onP2 = decodeInkBatch(await api.call('ink.strokes', { page: p2, ids: [b] }));
    expect(onP2.records[0]?.xf).toEqual([2, 0, 0, 2, 0, -50]);
    expect(onP2.records[0]?.style?.colour).toEqual({ code: 2 });

    // Undo the move: b is back on page 1 and gone from page 2; undo goes to the source page,
    // redo to the target page.
    const undo = await api.call('edit.undo', { session });
    expect(undo.applied).toBe(true);
    expect(undo.location).toMatchObject({ at: 'page', course, section, page });
    expect((await api.call('edit.redo', { session })).location).toMatchObject({ page: p2 });
    await api.call('edit.undo', { session });
    expect(undo.ink.map((d) => d.page).sort()).toEqual([page, p2].sort());
    expect(undo.ink.find((d) => d.page === page)?.upserted).toEqual([b]);
    expect(undo.ink.find((d) => d.page === p2)?.removed).toEqual([b]);

    // Undo everything, then redo everything.
    let steps = 1;
    while ((await api.call('edit.undo', { session })).applied) steps++;
    expect(steps).toBe(7);
    // The first step created the course; undoing it leaves an empty library.
    expect((await api.call('library.list', {})).courses).toHaveLength(0);
    while ((await api.call('edit.redo', { session })).applied) steps--;
    expect(steps).toBe(0);
    expect(decodeInkBatch(await api.call('ink.page', { page: p2 })).records).toHaveLength(2);
    ink = decodeInkBatch(await api.call('ink.page', { page }));
    expect(ink.records.map((r) => r.id)).toEqual([c]);
  });

  it('gives the pieces of a precise erase the author, transform and style of their parent', async () => {
    const { api, session, page } = await setup();
    // Two authors on one page: a stroke from another device, as sync will bring it.
    api.seedInk(page, [stroke(500)], '01KCB0JR0000000000000000ZZ');
    const foreign = must(decodeInkBatch(await api.call('ink.page', { page })).records[0]);
    const mine = ids.next();
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: mine, stroke: stroke() }]),
    });
    await api.call('ink.transform', {
      session,
      page,
      ids: [foreign.id],
      matrix: [1, 0, 0, 1, 5, 0],
    });
    const [p1, p2, p3] = [ids.next(), ids.next(), ids.next()];
    await api.call('ink.erase', {
      session,
      page,
      remove: [foreign.id, mine],
      parents: [foreign.id, mine, mine],
      payload: batch(page, [
        { id: p1, stroke: stroke(501) },
        { id: p2, stroke: stroke(101) },
        { id: p3, stroke: stroke(102) },
      ]),
    });
    const after = decodeInkBatch(await api.call('ink.page', { page })).records;
    const piece = (id: string) => must(after.find((r) => r.id === id));
    expect(piece(p1).xf).toEqual([1, 0, 0, 1, 5, 0]);
    expect(piece(p1).author).toBe('01KCB0JR0000000000000000ZZ');
    expect(piece(p2).author).toBe('01KCB0JR0000000000000000SR');
    expect(piece(p2).xf).toBeUndefined();
    // Pieces carry nothing of their own, and every parent is removed in the same call.
    const styled = await rejects(
      api.call('ink.erase', {
        session,
        page,
        remove: [p2],
        parents: [p2],
        payload: batch(page, [{ id: ids.next(), stroke: stroke(), xf: [1, 0, 0, 1, 0, 0] }]),
      }),
    );
    expect(styled.params).toMatchObject({ reason: 'piece' });
    const orphan = await rejects(
      api.call('ink.erase', {
        session,
        page,
        remove: [],
        parents: [p2],
        payload: batch(page, [{ id: ids.next(), stroke: stroke() }]),
      }),
    );
    expect(orphan.params).toMatchObject({ reason: 'parent' });
  });

  it('never undoes what another window changed since (I10)', async () => {
    const { api, session, course, page } = await setup();
    const b = (await api.call('session.open', {})).session;
    const s = ids.next();
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: s, stroke: stroke() }]),
    });
    await api.call('ink.transform', { session, page, ids: [s], matrix: [1, 0, 0, 1, 10, 0] });
    await api.call('ink.transform', { session: b, page, ids: [s], matrix: [1, 0, 0, 1, 0, 20] });
    // A's undo of its move would reset B's move: it is skipped, and A's next step applies.
    const undo = await api.call('edit.undo', { session });
    expect(undo.applied).toBe(true);
    expect(undo.ink[0]?.removed).toEqual([s]);
    // B's undo still works on its own change: the stroke is gone, so nothing is left to do.
    expect((await api.call('edit.undo', { session: b })).applied).toBe(false);

    const kept = ids.next();
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: kept, stroke: stroke() }]),
    });
    await api.call('course.rename', { session, course, title: 'A' });
    await api.call('course.rename', { session: b, course, title: 'B' });
    await api.call('course.set_paper', {
      session: b,
      course,
      paper: { pattern: 'dotted', format: 'a4' },
    });
    // The rename is skipped (B renamed since); the step before it, A's stroke, is undone.
    const second = await api.call('edit.undo', { session });
    expect(second.ink[0]?.removed).toEqual([kept]);
    const c = await api.call('course.get', { course });
    expect(c.title).toBe('B');
    expect(c.paper.pattern).toBe('dotted');
    // B's own undo still restores its paper, then its title.
    await api.call('edit.undo', { session: b });
    expect((await api.call('course.get', { course })).paper.pattern).toBe('grid');
    await api.call('edit.undo', { session: b });
    expect((await api.call('course.get', { course })).title).toBe('A');
  });

  it('leaves a key to the window that wrote it last, also with the same value again', async () => {
    const { api, session, course, page } = await setup();
    const b = (await api.call('session.open', {})).session;
    const kept = ids.next();
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: kept, stroke: stroke() }]),
    });
    await api.call('course.rename', { session, course, title: 'A' });
    await api.call('course.rename', { session: b, course, title: 'B' });
    await api.call('course.rename', { session: b, course, title: 'A' });
    // The title reads as A's step left it, but B wrote it last: A's undo skips the rename and
    // takes back A's stroke instead.
    const undo = await api.call('edit.undo', { session });
    expect(undo.ink[0]?.removed).toEqual([kept]);
    expect((await api.call('course.get', { course })).title).toBe('A');
    // B still takes back its own two renames.
    await api.call('edit.undo', { session: b });
    expect((await api.call('course.get', { course })).title).toBe('B');
    await api.call('edit.undo', { session: b });
    expect((await api.call('course.get', { course })).title).toBe('A');
    // The skipped rename left the journal: A's redo brings back the stroke, nothing else.
    expect((await api.call('edit.redo', { session })).ink[0]?.upserted).toEqual([kept]);
    expect((await api.call('edit.redo', { session })).applied).toBe(false);
    expect((await api.call('course.get', { course })).title).toBe('A');
  });

  it('never puts ink back onto a page that is gone, and answers the last page instead', async () => {
    const { api, session, course, section, page } = await setup();
    const b = (await api.call('session.open', {})).session;
    const page2 = ids.next();
    const [mine, theirs] = [ids.next(), ids.next()];
    await api.call('ink.add', {
      session,
      page: page2,
      new_page: { course, section },
      payload: batch(page2, [{ id: mine, stroke: stroke() }]),
    });
    await api.call('ink.add', {
      session: b,
      page: page2,
      payload: batch(page2, [{ id: theirs, stroke: stroke(300) }]),
    });
    await api.call('edit.undo', { session: b });

    // A undoes the stroke that made page 2: the page is empty again and goes. The answer names
    // the last page of the lecture, where the UI shows the empty page that stands for it.
    const undo = await api.call('edit.undo', { session });
    expect(undo.ink).toEqual([{ page: page2, rev: 4, upserted: [], removed: [mine] }]);
    expect(undo.location).toEqual({ at: 'page', course, section, page });
    expect((await api.call('page.list', { course, section })).pages.map((p) => p.id)).toEqual([
      page,
    ]);

    // B's redo would put its stroke onto a page nobody can reach: nothing happens.
    const redo = await api.call('edit.redo', { session: b });
    expect(redo.applied).toBe(false);
    expect((await rejects(api.call('ink.page', { page: page2 }))).msgKey).toBe(
      'error.page_not_found',
    );

    // A's redo brings the page back with A's stroke, and goes there.
    const back = await api.call('edit.redo', { session });
    expect(back.location).toMatchObject({ at: 'page', page: page2, rect: { y: 100 } });
    const ink = decodeInkBatch(await api.call('ink.page', { page: page2 }));
    expect(ink.records.map((r) => r.id)).toEqual([mine]);

    // With no page left in the lecture the answer is the course.
    await api.call('edit.undo', { session });
    await api.call('page.trash', { session: b, page });
    const page3 = ids.next();
    await api.call('ink.add', {
      session,
      page: page3,
      new_page: { course, section },
      payload: batch(page3, [{ id: ids.next(), stroke: stroke() }]),
    });
    expect((await api.call('edit.undo', { session })).location).toEqual({ at: 'course', course });
  });

  // The twin of `a_stroke_behind_the_undo_that_removed_its_page_makes_the_page_again` in
  // crates/core/tests/contract.rs: the editor names `new_page` with every `ink.add`.
  it('makes a page again for a stroke sent behind the undo that removed it', async () => {
    const { api, session, course, section, page } = await setup();
    const page2 = ids.next();
    const new_page = { course, section };
    const add = (id: string, where?: typeof new_page) =>
      api.call('ink.add', {
        session,
        page: page2,
        ...(where ? { new_page: where } : {}),
        payload: batch(page2, [{ id, stroke: stroke() }]),
      });
    await add(ids.next(), new_page);
    await api.call('edit.undo', { session });
    const pages = async () =>
      (await api.call('page.list', { course, section })).pages.map((p) => [p.id, p.strokes]);
    expect(await pages()).toEqual([[page, 0]]);

    const next = ids.next();
    const refused = await rejects(add(next));
    expect([refused.code, refused.msgKey]).toEqual(['not_found', 'error.page_not_found']);
    await add(next, new_page);
    expect(await pages()).toEqual([
      [page, 0],
      [page2, 1],
    ]);
    const ink = decodeInkBatch(await api.call('ink.page', { page: page2 }));
    expect(ink.records.map((r) => r.id)).toEqual([next]);
    // On the page that is there again `new_page` changes nothing.
    await add(ids.next(), new_page);
    expect(await pages()).toEqual([
      [page, 0],
      [page2, 2],
    ]);
  });

  it('keeps a created course live when another window wrote on it', async () => {
    const api = new MockBackend();
    const a = (await api.call('session.open', {})).session;
    const b = (await api.call('session.open', {})).session;
    const { course, page } = await api.call('course.create', newCourse(a, 'Datenbanken'));
    const theirs = ids.next();
    await api.call('ink.add', {
      session: b,
      page,
      payload: batch(page, [{ id: theirs, stroke: stroke() }]),
    });
    expect((await api.call('edit.undo', { session: a })).applied).toBe(false);
    expect((await api.call('library.list', {})).courses.map((x) => x.id)).toEqual([course]);
    const ink = decodeInkBatch(await api.call('ink.page', { page }));
    expect(ink.records.map((r) => r.id)).toEqual([theirs]);
  });

  it('keeps ink written onto a page another window trashed', async () => {
    const { api, session, course, section, page } = await setup();
    const b = (await api.call('session.open', {})).session;
    await api.call('page.trash', { session: b, page });
    const r = await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: ids.next(), stroke: stroke() }]),
    });
    expect(r.in_trash).toBe(true);
    await api.call('section.trash', { session: b, course, section });
    const next = ids.next();
    const r2 = await api.call('ink.add', {
      session,
      page: next,
      new_page: { course, section },
      payload: batch(next, [{ id: ids.next(), stroke: stroke() }]),
    });
    expect(r2.in_trash).toBe(true);
    expect(decodeInkBatch(await api.call('ink.page', { page: next })).records).toHaveLength(1);
    await api.call('trash.empty', { session: b });
    const gone = await rejects(
      api.call('ink.add', {
        session,
        page,
        payload: batch(page, [{ id: ids.next(), stroke: stroke() }]),
      }),
    );
    expect(gone.code).toBe('not_found');
  });

  it('records the reading position', async () => {
    const { api, session, course, section, page } = await setup();
    expect(await api.call('position.last', {})).toEqual({});
    expect(await api.call('position.set', { session, course, page, y: 420.5 })).toBeNull();
    const last = await api.call('position.last', {});
    expect(last.position).toMatchObject({ course, section, page, y: 420.5 });
    await api.call('page.trash', { session, page });
    expect(await api.call('position.last', {})).toEqual({});
  });

  it('undoes only the own session and scrolls to the change', async () => {
    const { api, session, page } = await setup();
    const other = (await api.call('session.open', {})).session;
    const mine = ids.next();
    const theirs = ids.next();
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: mine, stroke: stroke(400) }]),
    });
    await api.call('ink.add', {
      session: other,
      page,
      payload: batch(page, [{ id: theirs, stroke: stroke() }]),
    });
    const undo = await api.call('edit.undo', { session });
    expect(undo.ink[0]?.removed).toEqual([mine]);
    expect(undo.location).toMatchObject({ at: 'page', rect: { x: 10, y: 400, w: 40, h: 5 } });
    const left = decodeInkBatch(await api.call('ink.page', { page }));
    expect(left.records.map((r) => r.id)).toEqual([theirs]);
    // The course holds the other window's ink, so undoing its creation leaves it live.
    expect((await api.call('edit.undo', { session })).applied).toBe(false);
    expect((await api.call('library.list', {})).courses).toHaveLength(1);
  });

  it('keeps at most 200 steps and clears redo on a new step', async () => {
    const { api, session, page } = await setup();
    for (let i = 0; i < 205; i++) {
      await api.call('ink.add', {
        session,
        page,
        payload: batch(page, [{ id: ids.next(), stroke: stroke(i) }]),
      });
    }
    let n = 0;
    while ((await api.call('edit.undo', { session })).applied) n++;
    expect(n).toBe(200);
    await api.call('edit.redo', { session });
    await api.call('course.rename', {
      session,
      course: must((await api.call('library.list', {})).courses[0]).id,
      title: 'ThI',
    });
    expect((await api.call('edit.redo', { session })).applied).toBe(false);
  });

  it('moves to the trash, restores with parents, and purges for good', async () => {
    const { api, session, course, section, page } = await setup();
    await api.call('page.trash', { session, page });
    await api.call('course.trash', { session, course });
    expect((await api.call('library.list', {})).courses).toHaveLength(0);
    let trash = await api.call('trash.list', {});
    expect(trash.items.map((i) => i.target.kind)).toEqual(['course', 'page']);
    expect(trash.items[1]).toMatchObject({ page_number: 1, section: { number: 1 } });
    expect(must(trash.items[0]).purge_at - must(trash.items[0]).trashed_at).toBe(30 * 86_400_000);
    expect((await rejects(api.call('course.get', { course }))).code).toBe('conflict');

    // Restoring the page brings back its course as well.
    const restored = await api.call('trash.restore', {
      session,
      target: { kind: 'page', page },
    });
    expect(restored.location).toEqual({ at: 'page', course, section, page });
    expect((await api.call('library.list', {})).courses).toHaveLength(1);
    expect((await api.call('trash.list', {})).items).toHaveLength(0);

    // Undo the restore, then purge: undo can no longer bring it back.
    await api.call('edit.undo', { session });
    trash = await api.call('trash.list', {});
    expect(trash.items).toHaveLength(2);
    const purged = await api.call('trash.empty', { session });
    expect(purged.items).toBe(2);
    expect((await api.call('trash.list', {})).items).toHaveLength(0);
    expect((await rejects(api.call('ink.page', { page }))).code).toBe('not_found');
    while ((await api.call('edit.undo', { session })).applied);
    expect((await api.call('library.list', {})).courses).toHaveLength(0);
    expect(
      (await rejects(api.call('trash.purge', { session, targets: [{ kind: 'course', course }] })))
        .msgKey,
    ).toBe('error.not_in_trash');
  });

  it('finds course titles with umlauts, ß and word starts, in pages of 50', async () => {
    const { api, session, course } = await setup();
    await api.call('course.create', newCourse(session, 'Übungen zur Straßenplanung'));
    const find = (text: string) => api.call('search.find', { text });
    const one = await find('informatik');
    expect(one.total).toBe(1);
    expect(one.next).toBeUndefined();
    expect(must(one.hits[0])).toEqual({
      kind: 'course',
      course,
      course_title: 'Theoretische Informatik',
      snippet: 'Theoretische Informatik',
      matches: [{ start: 13, end: 23 }],
    });
    for (const q of ['ubungen', 'uebungen', 'ÜBUNGEN', 'strassen', 'üb str']) {
      expect((await find(q)).hits.map((h) => h.course_title)).toEqual([
        'Übungen zur Straßenplanung',
      ]);
    }
    expect((await find('planung')).total).toBe(1);
    expect((await find('lan')).total).toBe(0);
    expect((await find('')).total).toBe(0);
    for (const q of ['ü', 'ü.', 'ü s', '. .']) expect((await find(q)).total).toBe(0);
    expect((await find('üb')).total).toBe(1);
    await api.call('course.trash', { session, course });
    expect((await find('informatik')).total).toBe(0);
    for (let n = 0; n < 60; n++)
      await api.call('course.create', newCourse(session, `Seminar ${n}`));
    const first = await api.call('search.find', { text: 'seminar' });
    expect([first.total, first.hits.length, first.next]).toEqual([60, 50, 50]);
    const second = await api.call('search.find', { text: 'seminar', cursor: must(first.next) });
    expect([second.hits.length, second.next]).toEqual([10, undefined]);
    await api.call('search.set_pdf_text', {
      session,
      pdf: 'a'.repeat(64),
      pages: [[{ text: 'Folie', rect: [0, 0, 10, 10] }]],
    });
    expect((await find('folie')).total).toBe(0);
    expect(await api.call('search.rebuild', { session })).toEqual({ documents: 62 });
  });

  it('sends events to the subscribed topics', async () => {
    const { api, session, course, page } = await setup();
    const got: ApiEvent[] = [];
    const off = api.events(
      [{ topic: 'library' }, { topic: 'page', page }, { topic: 'session', session }],
      (e) => got.push(e),
    );
    await api.call('ink.add', {
      session,
      page,
      payload: batch(page, [{ id: ids.next(), stroke: stroke() }]),
    });
    await flush();
    const ink = got.find((e) => e.type === 'ink_changed');
    expect(ink).toMatchObject({ type: 'ink_changed', session, delta: { page, rev: 1 } });
    expect(got.some((e) => e.type === 'library_changed')).toBe(true);
    expect(got.some((e) => e.type === 'undo_changed')).toBe(true);
    expect(got.some((e) => e.type === 'course_changed')).toBe(false);
    off();
    got.length = 0;
    await api.call('course.rename', { session, course, title: 'Neu' });
    await flush();
    expect(got).toHaveLength(0);
  });

  it('names the session that caused a course change', async () => {
    // The same scenario as `a_course_change_names_the_session_that_caused_it` in
    // crates/core/tests/regressions.rs.
    const { api, session: a, course, section, page } = await setup();
    const { session: b } = await api.call('session.open', {});
    const got: ApiEvent[] = [];
    api.events([{ topic: 'course', course }], (e) => got.push(e));
    const take = async () => {
      await flush();
      return got.splice(0);
    };
    const by = (session: string) => [{ type: 'course_changed', course, session }];

    await api.call('ink.add', {
      session: a,
      page,
      payload: batch(page, [{ id: ids.next(), stroke: stroke() }]),
    });
    expect(await take()).toEqual(by(a));
    const page2 = ids.next();
    await api.call('ink.add', {
      session: b,
      page: page2,
      new_page: { course, section },
      payload: batch(page2, [{ id: ids.next(), stroke: stroke() }]),
    });
    expect(await take()).toEqual(by(b));

    expect((await api.call('edit.undo', { session: a })).applied).toBe(true);
    expect(await take()).toEqual(by(a));
    expect((await api.call('edit.redo', { session: a })).applied).toBe(true);
    expect(await take()).toEqual(by(a));

    await api.call('page.trash', { session: b, page: page2 });
    expect(await take()).toEqual(by(b));
    await api.call('trash.purge', { session: a, targets: [{ kind: 'page', page: page2 }] });
    expect(await take()).toEqual(by(a));
  });

  it('keeps preferences and announces changes', async () => {
    const api = new MockBackend();
    const prefs = await api.call('prefs.get', {});
    expect(prefs.pen).toEqual({ kind: 'fountain', ink: 'ink', width: 240 });
    expect(prefs.highlighter).toEqual({ colour: 'yellow', width: 2400 });
    const got: ApiEvent[] = [];
    api.events([{ topic: 'prefs' }], (e) => got.push(e));
    const next = await api.call('prefs.set', { handedness: 'left', pen_helper: 'off' });
    expect(next).toMatchObject({ handedness: 'left', pen_helper: 'off', appearance: 'auto' });
    await flush();
    expect(got).toEqual([{ type: 'prefs_changed', prefs: next }]);
    expect((await rejects(api.call('prefs.set', { theme_dark: 'Nope!' }))).code).toBe(
      'bad_request',
    );
  });

  it('seeds demo courses in both languages', async () => {
    for (const lang of ['de', 'en'] as const) {
      const api = demoBackend(lang, { now: () => 1_765_584_000_000 });
      const lib = await api.call('library.list', {});
      expect(lib.courses.map((c) => c.title).sort()).toEqual([...DEMO_COURSES[lang]].sort());
      expect(lib.courses[0]?.title).toBe(DEMO_COURSES[lang][0]);
      const first = must(lib.courses[0]);
      const course = await api.call('course.get', { course: first.id });
      const last = must(course.sections.at(-1));
      const page = must(last.first_page);
      expect(decodeInkBatch(await api.call('ink.page', { page })).records.length).toBeGreaterThan(
        3,
      );
      expect((await api.call('trash.list', {})).items).toHaveLength(1);
    }
  });

  it("stores a PDF ahead of its import and takes slides back without the person's pages", async () => {
    const { api, session, course, section, page } = await setup();
    const bytes = new TextEncoder().encode('%PDF-1.4 four slides');
    const pages = [1, 2, 3, 4].map(() => ({ w: 960, h: 540 }));
    const token = api.dropPdf('slides.pdf', bytes);
    // The copy changes nothing in the lecture; the grant stays for the import.
    const stored = await api.call('pdf.store', { token });
    expect((await api.call('page.list', { course, section })).pages).toHaveLength(1);
    const done = await api.call('pdf.import', {
      session,
      course,
      section,
      new_lecture: false,
      token,
      pages,
    });
    expect(done.blob).toBe(stored.blob);
    expect(done.already).toBe(false);
    expect(done.pages[0]).toBe(page);
    const third = must(done.pages[2]);
    const add = (on: string) =>
      api.call('ink.add', {
        session,
        page: on,
        payload: batch(on, [{ id: ids.next(), stroke: stroke() }]),
      });
    await add(page);
    await add(third);
    const gone = await api.call('pdf.remove', {
      session,
      course,
      section,
      blob: done.blob,
      lecture: false,
    });
    // The page that was there before and the page with ink stay, without the slide.
    expect(gone.kept).toEqual([page, third]);
    expect(gone.trashed).toEqual([done.pages[1], done.pages[3]]);
    const list = await api.call('page.list', { course, section });
    expect(list.pages.map((p) => [p.id, p.strokes, p.background])).toEqual([
      [page, 1, undefined],
      [third, 1, undefined],
    ]);
    // One step: an undo brings the slides back behind the ink.
    await api.call('edit.undo', { session });
    const back = await api.call('page.list', { course, section });
    expect(back.pages.map((p) => p.id)).toEqual(done.pages);
    expect(back.pages.every((p) => p.background?.blob === done.blob)).toBe(true);

    // A lecture the import made goes as a whole while it is empty, and stays once written in.
    for (const written of [false, true]) {
      const lecture = ids.next();
      const fresh = await api.call('pdf.import', {
        session,
        course,
        section: lecture,
        new_lecture: true,
        token: api.dropPdf('slides.pdf', bytes),
        pages,
      });
      if (written) await add(must(fresh.pages[1]));
      const removed = await api.call('pdf.remove', {
        session,
        course,
        section: lecture,
        blob: fresh.blob,
        lecture: true,
      });
      expect(removed.lecture_trashed).toBe(!written);
      expect(removed.kept).toEqual(written ? [fresh.pages[0], fresh.pages[1]] : []);
    }
  });

  it('imports a dropped PDF as pages with backgrounds, once per lecture', async () => {
    const { api, session, course, section, page } = await setup();
    const bytes = new TextEncoder().encode('%PDF-1.4 slides');
    const pages = [
      { w: 595, h: 842 },
      { w: 960, h: 540 },
    ];
    const dropped: string[] = [];
    api.events([{ topic: 'files' }], (e) => {
      if (e.type === 'file_dropped') dropped.push(e.token);
    });
    const token = api.dropPdf('slides.pdf', bytes);
    await Promise.resolve();
    expect(dropped).toEqual([token]);
    expect(await api.call('pdf.file', { token })).toEqual({
      name: 'slides.pdf',
      size: bytes.length,
    });
    expect(await api.call('pdf.read', { token, offset: 1, len: 3 })).toEqual(bytes.slice(1, 4));
    const done = await api.call('pdf.import', {
      session,
      course,
      section,
      new_lecture: false,
      token,
      pages,
    });
    expect(done.pdf_pages).toBe(2);
    expect(done.created).toBe(1);
    expect(done.pages[0]).toBe(page);
    const list = await api.call('page.list', { course, section });
    expect(list.pages.map((p) => p.id)).toEqual(done.pages);
    expect(list.pages[1]?.background).toEqual({
      blob: done.blob,
      page: 2,
      rect: { x: 0, y: 0, w: 1000, h: 562.5 },
    });
    expect(await api.call('blob.read', { blob: done.blob, offset: 5, len: 3 })).toEqual(
      bytes.slice(5, 8),
    );
    // The token is used up.
    const used = await rejects(
      api.call('pdf.import', { session, course, section, new_lecture: false, token, pages }),
    );
    expect(used.msgKey).toBe('error.file_token');
    const again = await api.call('pdf.import', {
      session,
      course,
      section,
      new_lecture: false,
      token: api.dropPdf('slides.pdf', bytes),
      pages,
    });
    expect(again.created).toBe(0);
    expect(again.pages).toEqual(done.pages);
    await api.call('edit.undo', { session });
    expect((await api.call('page.list', { course, section })).pages).toHaveLength(1);

    // A drop in Kurs: a new lecture in the same undo step.
    const lecture = ids.next();
    const fresh = await api.call('pdf.import', {
      session,
      course,
      section: lecture,
      new_lecture: true,
      token: api.dropPdf('slides.pdf', bytes),
      pages,
    });
    expect(fresh.pages[0]).toBe(firstPageId(lecture));
    expect((await api.call('course.get', { course })).sections.map((x) => x.number)).toEqual([
      1, 2,
    ]);
    await api.call('edit.undo', { session });
    expect((await api.call('course.get', { course })).sections).toHaveLength(1);

    const fresh2 = api.dropPdf('slides.pdf', bytes);
    for (const [bad, key] of [
      [[{ w: 1, h: 1000 }], 'error.pdf_page_size'],
      [[], 'error.pdf_empty'],
    ] as const) {
      const err = await rejects(
        api.call('pdf.import', {
          session,
          course,
          section,
          new_lecture: false,
          token: fresh2,
          pages: [...bad],
        }),
      );
      expect(err.msgKey).toBe(key);
    }
    const text = api.dropPdf('notes.txt', new TextEncoder().encode('just notes'));
    expect((await rejects(api.call('pdf.file', { token: text }))).msgKey).toBe('error.pdf_invalid');
    expect((await rejects(api.call('pdf.file', { token: 'nope' }))).msgKey).toBe(
      'error.file_token',
    );
  });
});
