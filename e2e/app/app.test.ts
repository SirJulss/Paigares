// Test 1 in the real app (plan, "Releases statt großem Wurf": writing and saving on Linux): the
// `paigares-app` binary with the UI it embeds, the core on SQLite and the pen plugin, driven
// through tauri-driver under Xvfb. What the browser e2e (`e2e/tests`) shows against the
// MockBackend, these tests show against the real core: the first start, a course, a stroke, undo
// and redo, the trash, a normal restart, and `kill -9` after an acknowledged stroke.
//
// Every test starts on its own empty data directory. `run.sh` builds the app and runs this file;
// docs/runbooks/test-1.md says how.

import assert from 'node:assert/strict';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { isDeepStrictEqual } from 'node:util';
import { App, freshDataDir, removeDir, SessionBus } from './harness.ts';
import { HomeServer } from './home-server.ts';
import { inflateSync } from 'node:zlib';
import { slidePdf } from '../../packages/api/src/demo-pdf.ts';
import { photoPdf } from '../photo-pdf.ts';
import { waitFor, type Point, type PointerKind } from './webdriver.ts';

const COURSE = 'Theoretische Informatik';
const SECOND_COURSE = 'Analysis';
const ENTER = '';
const ESCAPE = '';
const CONTROL = '';
/** Rounds of the kill test; `PAIGARES_KILL_ROUNDS=50` for a longer run. */
const KILL_ROUNDS = Number(process.env['PAIGARES_KILL_ROUNDS'] ?? 5);
const SHOTS = join(import.meta.dirname, 'test-results');
mkdirSync(SHOTS, { recursive: true });

interface Place {
  course: string;
  section: string;
  page: string;
}

interface PageList {
  pages: { id: string; number: number; rev: number; strokes: number }[];
}

/** Runs `body` on a fresh data directory and removes it afterwards, whatever happened. */
async function withDataDir(body: (dir: string) => Promise<void>): Promise<void> {
  const dir = freshDataDir();
  try {
    await body(dir);
  } finally {
    removeDir(dir);
  }
}

/** Runs `body` with a started app and stops it afterwards. */
async function withApp(dir: string, body: (app: App) => Promise<void>): Promise<void> {
  const app = await App.start(dir);
  try {
    await body(app);
  } finally {
    await app.stop();
  }
}

async function shot(app: App, name: string): Promise<void> {
  writeFileSync(join(SHOTS, `${name}.png`), await app.session.screenshot());
}

/** The course, lecture and page the editor shows, from its address. */
async function place(app: App): Promise<Place> {
  const route = await waitFor(
    'the editor route',
    () => app.route(),
    (r) => /^\/course\/[0-9A-Z]{26}\/lecture\/[0-9A-Z]{26}\/page\/[0-9A-Z]{26}$/.test(r),
  );
  const [, , course = '', , section = '', , page = ''] = route.split('/');
  return { course, section, page };
}

/** Strokes on a page as the core has them saved. */
async function strokes(app: App, at: Place): Promise<number> {
  const list = await app.core<PageList>('page.list', { course: at.course, section: at.section });
  return list.pages.find((p) => p.id === at.page)?.strokes ?? 0;
}

async function waitForStrokes(app: App, at: Place, count: number): Promise<void> {
  await waitFor(
    `${count} saved stroke(s)`,
    () => strokes(app, at),
    (n) => n === count,
  );
}

/** Bibliothek → "Create course" → name → Enter: Vorlesung 1 opens. */
async function createCourse(app: App, name: string): Promise<Place> {
  await app.press('Create course');
  const field = await waitFor('the name field', () => app.session.find('input[type="text"]'));
  assert.ok(field);
  await app.session.type(field, name);
  await app.session.keys(ENTER);
  const at = await place(app);
  await app.editorReady();
  return at;
}

/**
 * Opens lecture 1 of the course again after a restart. The app reopens the page by itself
 * (plan, "Start": closed less than 2 h ago, and opening a lecture records where the person
 * reads). Where it did not within 2 s, the test goes there as a person does: Bibliothek → the
 * course → Vorlesung 1, by the links' addresses, which stay when the screens rename them.
 */
async function openLecture(app: App, at: Place): Promise<void> {
  const lecture = `/course/${at.course}/lecture/${at.section}`;
  try {
    await waitFor(
      'the reopened lecture',
      () => app.route(),
      (r) => r.startsWith(lecture),
      2_000,
    );
  } catch {
    await app.pressHref(`/course/${at.course}`);
    await waitFor(
      'the course screen',
      () => app.route(),
      (r) => r === `/course/${at.course}`,
    );
    await app.pressHref(`/lecture/${at.section}`);
  }
  assert.deepEqual(await place(app), at);
  await app.editorReady();
}

let pointer: Promise<PointerKind> | undefined;

/**
 * What the driver can write with: pen pointer actions if WebKitWebDriver performs them in full,
 * else the mouse. Found out once, in an app of its own: WebKitWebDriver 2.5x sends a pen's
 * `pointerdown` but neither its moves nor its `pointerup`, so that contact stays open until
 * the next press closes it (the test "a pen contact that never lifts" below).
 */
function pointerKind(t: TestContext): Promise<PointerKind> {
  pointer ??= (async () => {
    let kind: PointerKind = 'mouse';
    await withDataDir((dir) =>
      withApp(dir, async (app) => {
        const at = await createCourse(app, COURSE);
        try {
          await app.session.stroke('pen', await strokePoints(app, 0.3));
          await waitFor(
            'a stroke by pen',
            () => strokes(app, at),
            (n) => n === 1,
            3_000,
          );
          kind = 'pen';
        } catch (error) {
          t.diagnostic(`pen pointer actions did not write: ${String(error).slice(0, 120)}`);
        }
      }),
    );
    t.diagnostic(`pointer actions: ${kind}`);
    return kind;
  })();
  return pointer;
}

/** A slightly wavy line across the page at `row` (a fraction of the page width from the top). */
function strokePoints(app: App, row: number) {
  return app.onPage(
    [0.2, 0.26, 0.32, 0.38, 0.44, 0.5].map((x, i) => ({ x, y: row + (i % 2) * 0.012 })),
  );
}

/** Writes one stroke at `row` and waits until the core has saved it. */
async function writeStroke(t: TestContext, app: App, at: Place, row: number): Promise<void> {
  const kind = await pointerKind(t);
  const before = await strokes(app, at);
  await app.session.stroke(kind, await strokePoints(app, row));
  await waitForStrokes(app, at, before + 1);
}

test('first start, a course, a stroke, undo and redo, trash and restore', async (t) => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      // The first start shows the library, empty.
      assert.equal(await app.route(), '');
      const text = await app.session.execute<string>('return document.body.innerText;');
      assert.match(text, /No courses yet/);
      assert.deepEqual(await app.core('library.list'), { courses: [] });
      await shot(app, '1-first-start');

      // Create a course: lecture 1 opens, ready for ink.
      const at = await createCourse(app, COURSE);
      assert.equal(await strokes(app, at), 0);

      // A stroke is saved by the time the core answers for it.
      await writeStroke(t, app, at, 0.3);
      const ink = await app.inkPage(at.page);
      assert.deepEqual([ink.magic, ink.records], ['PGIB', 1]);
      await shot(app, '2-editor-with-a-stroke');

      // Undo and redo, from the bar.
      await app.act('edit.undo');
      await waitForStrokes(app, at, 0);
      await app.act('edit.redo');
      await waitForStrokes(app, at, 1);

      // Until Test 3 the bar has no Ansicht (plan, "Ansicht bis Test 3"): ⋮ starts with
      // Seitenübersicht and the zoom row.
      assert.equal(await app.session.find('.bar [data-action="view.menu"]'), undefined);
      await app.act('more.open');
      const items = await waitFor(
        'the menu ⋮',
        () =>
          app.session.execute<string[]>(
            `return [...document.querySelectorAll('[role="menu"] [data-action]')]
               .map((el) => el.getAttribute('data-action'));`,
          ),
        (ids) => ids.length > 0,
      );
      assert.deepEqual(items.slice(0, 4), ['view.pages', 'zoom.out', 'zoom.in', 'zoom.fit']);
      await app.session.keys(ESCAPE);
      await waitFor('the menu to close', () =>
        app.session.execute<boolean>(`return document.querySelector('[role="menu"]') === null;`),
      );

      // Up to the course, then the course goes to the trash: the library is empty again.
      await app.act('nav.back');
      await waitFor(
        'the course screen',
        () => app.route(),
        (r) => r === `/course/${at.course}`,
      );
      await app.act('more.open');
      await app.press('Move course to trash');
      await waitFor(
        'the library',
        () => app.route(),
        (r) => r === '/',
      );
      await waitFor(
        'the empty library',
        () => app.core<{ courses: unknown[] }>('library.list'),
        (l) => l.courses.length === 0,
      );

      // Papierkorb → Wiederherstellen.
      await app.act('more.open');
      await app.press('Trash');
      await app.press(`Restore “${COURSE}”`);
      await waitFor(
        'the empty trash',
        () => app.session.execute<string>('return document.body.innerText;'),
        (body) => body.includes('The trash is empty'),
      );
      await shot(app, '3-trash-after-restore');

      // The course is back with its lecture and its ink.
      await app.act('nav.back');
      await waitFor(
        'the course in the library',
        () => app.session.execute<string>('return document.body.innerText;'),
        (body) => body.includes(COURSE),
      );
      const library = await app.core<{ courses: { id: string; title: string }[] }>('library.list');
      assert.deepEqual(
        library.courses.map((c) => [c.id, c.title]),
        [[at.course, COURSE]],
      );
      assert.equal(await strokes(app, at), 1);
      await shot(app, '4-library-with-the-course');
    }),
  );
});

test('a pen contact that never lifts is closed by the next press, and both are saved', async () => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      const at = await createCourse(app, COURSE);
      // WebKitWebDriver's pen goes down and never lifts. Before the fix the editor then waited
      // for that lift for good: the mouse could not write, and nothing was saved.
      await app.session.stroke('pen', await strokePoints(app, 0.3));
      await new Promise((resolve) => setTimeout(resolve, 300));
      const afterPen = await strokes(app, at);
      assert.ok(afterPen <= 1, `one pen contact made ${afterPen} strokes`);

      // The mouse presses: the pen cannot still be down. What it drew is kept, the mouse writes.
      await app.session.stroke('mouse', await strokePoints(app, 0.4));
      await waitForStrokes(app, at, 2);

      // What waits for the pen to lift runs again: Rückgängig from the bar takes one stroke back.
      await app.act('edit.undo');
      await waitForStrokes(app, at, 1);
      // And the pen contact is over for the rest of the app too: a tool can be picked.
      await app.act('tool.eraser');
      await waitFor(
        'the eraser to be the tool',
        () =>
          app.session.execute<string | null>(
            `return document.querySelector('[data-action="tool.eraser"]').getAttribute('aria-pressed');`,
          ),
        (pressed) => pressed === 'true',
      );
    }),
  );
});

test('quit and start again: the stroke is there', async (t) => {
  await withDataDir(async (dir) => {
    let at: Place | undefined;
    const first = await App.start(dir);
    try {
      at = await createCourse(first, COURSE);
      await writeStroke(t, first, at, 0.3);
      await writeStroke(t, first, at, 0.4);
      // Scrolling records the reading position (docs/api/test1.md §6.8).
      await first.session.wheel((await first.onPage([{ x: 0.5, y: 0.3 }]))[0] as Point, 120);
      await waitFor(
        'the reading position',
        () => first.core<{ position?: { page: string } }>('position.last'),
        (last) => last.position?.page === at?.page,
      );
      await first.quit();
    } finally {
      await first.stop();
    }
    const where = at;
    await withApp(dir, async (app) => {
      assert.equal(await strokes(app, where), 2);
      assert.equal((await app.inkPage(where.page)).records, 2);
      // Closed less than 2 h ago: the app opens the page it was closed on (plan, "Start").
      assert.deepEqual(await place(app), where);
      await app.editorReady();
      await shot(app, '5-after-a-restart');
      // And the page takes ink again.
      await writeStroke(t, app, where, 0.5);
      assert.equal(await strokes(app, where), 3);
    });
  });
});

/** Tool and colour byte of every stroke on a page, as the core stored them (stroke format v1). */
async function styles(app: App, page: string): Promise<{ tool: number; colour: number }[]> {
  return app.session.executeAsync(
    `const name = new TextEncoder().encode('ink.page');
     const args = new TextEncoder().encode(JSON.stringify({ page: arguments[0] }));
     const frame = new Uint8Array(10 + name.length + args.length);
     const view = new DataView(frame.buffer);
     frame.set([0x50, 0x47, 0x43, 0x31], 0);
     view.setUint16(4, name.length, true);
     frame.set(name, 6);
     view.setUint32(6 + name.length, args.length, true);
     frame.set(args, 10 + name.length);
     const bytes = new Uint8Array(await window.__TAURI_INTERNALS__.invoke('call_bin', frame));
     const batch = new DataView(bytes.buffer);
     const out = [];
     let at = 36;
     for (let i = 0; i < batch.getUint32(32, true); i++) {
       const flags = bytes[at + 16];
       const len = batch.getUint32(at + 20, true);
       out.push({ tool: bytes[at + 24 + 2], colour: bytes[at + 24 + 4] });
       at += 24 + len + (flags & 1 ? 24 : 0) + (flags & 2 ? 8 : 0) + (flags & 4 ? 16 : 0);
     }
     return out;`,
    page,
  );
}

/** Opens the popover of the active Stift or Textmarker, picks `colour` and closes it again. */
async function pickColour(app: App, action: string, colour: string): Promise<void> {
  await app.act(action);
  const swatch = await waitFor(`the swatch ${colour}`, () =>
    app.session.find(`[role="dialog"] input[aria-label="${colour}"]`),
  );
  assert.ok(swatch);
  await app.session.click(swatch);
  await app.session.keys(ESCAPE);
}

interface WritingPrefs {
  pen: { kind: string; ink: string; width: number };
  highlighter: { colour: string; width: number };
}

// Owner decision of 19 December 2026: one Stift and one Textmarker (docs/screens/editor.md,
// acceptance criteria 3 and 4). Both write with their own tool and colour, and both keep their
// settings over a restart.
test('the Stift and the Textmarker write and keep their settings over a restart', async (t) => {
  await withDataDir(async (dir) => {
    let at: Place | undefined;
    const first = await App.start(dir);
    try {
      at = await createCourse(first, COURSE);
      // The Stift is the active tool: one tap opens its popover. Red, then a stroke.
      await pickColour(first, 'pen.main', 'Red');
      await writeStroke(t, first, at, 0.3);
      // One tap takes the Textmarker, the next opens its popover. Pink, then a stroke.
      await first.act('pen.marker');
      await pickColour(first, 'pen.marker', 'Pink');
      await writeStroke(t, first, at, 0.4);
      await shot(first, '8-stift-and-textmarker');
      // Fountain pen in red (tool 0, ink 2), the highlighter in pink (tool 3, colour 19).
      assert.deepEqual(await styles(first, at.page), [
        { tool: 0, colour: 2 },
        { tool: 3, colour: 19 },
      ]);
      await first.quit();
    } finally {
      await first.stop();
    }
    const where = at;
    await withApp(dir, async (app) => {
      const prefs = await app.core<WritingPrefs>('prefs.get');
      assert.deepEqual(prefs.pen, { kind: 'fountain', ink: 'red', width: 240 });
      assert.deepEqual(prefs.highlighter, { colour: 'pink', width: 2400 });
      assert.deepEqual(await place(app), where);
      await app.editorReady();
      // The editor starts with the Stift; key 2 takes the Textmarker, which writes in pink.
      await app.session.keys('2');
      await waitFor(
        'the Textmarker pressed',
        () =>
          app.session.execute<string | null>(
            `return document.querySelector('[data-action="pen.marker"]')?.getAttribute('aria-pressed') ?? null;`,
          ),
        (pressed) => pressed === 'true',
      );
      await writeStroke(t, app, where, 0.5);
      assert.deepEqual((await styles(app, where.page)).at(-1), { tool: 3, colour: 19 });
    });
  });
});

test('written without scrolling, quit and start again: the lecture reopens', async (t) => {
  await withDataDir(async (dir) => {
    let at: Place | undefined;
    const first = await App.start(dir);
    try {
      at = await createCourse(first, COURSE);
      await writeStroke(t, first, at, 0.3);
      // No scroll: opening the lecture told the core where the person reads.
      await waitFor(
        'the reading position of the opened lecture',
        () => first.core<{ position?: { page: string } }>('position.last'),
        (last) => last.position?.page === at?.page,
      );
      await first.quit();
    } finally {
      await first.stop();
    }
    const where = at;
    await withApp(dir, async (app) => {
      // Closed less than 2 h ago: the app opens the lecture, not the Bibliothek.
      assert.deepEqual(await place(app), where);
      await app.editorReady();
      assert.equal(await strokes(app, where), 1);
    });
  });
});

test('kill -9 right after an acknowledged stroke: nothing saved is lost', async (t) => {
  await withDataDir(async (dir) => {
    let at: Place | undefined;
    let written = 0;
    // Rounds on the same library: write, kill at once, start again, look.
    for (let round = 0; round < KILL_ROUNDS; round++) {
      const app = await App.start(dir);
      try {
        if (!at) at = await createCourse(app, COURSE);
        else {
          // Whole after the kill: the library, the page list and the ink all read.
          const library = await app.core<{ courses: { id: string }[] }>('library.list');
          assert.deepEqual(
            library.courses.map((c) => c.id),
            [at.course],
          );
          assert.equal(await strokes(app, at), written, `after kill ${round}`);
          const ink = await app.inkPage(at.page);
          assert.deepEqual([ink.magic, ink.records], ['PGIB', written]);
          await openLecture(app, at);
        }
        // `writeStroke` returns as soon as the core answers with the stroke saved.
        await writeStroke(t, app, at, 0.1 + (written % 10) * 0.04);
        written += 1;
        await app.kill();
      } finally {
        await app.stop();
      }
    }
    const where = at as Place;
    // One more kill, this time with the last stroke's call still on its way: that stroke may
    // be lost or kept, whole either way, and nothing else changes (plan: "kill -9 verliert
    // höchstens den letzten Strich").
    const racing = await App.start(dir);
    try {
      assert.equal(await strokes(racing, where), written);
      await openLecture(racing, where);
      await racing.session.stroke(await pointerKind(t), await strokePoints(racing, 0.52));
      await racing.kill();
    } finally {
      await racing.stop();
    }
    await withApp(dir, async (app) => {
      const saved = await strokes(app, where);
      assert.ok(saved === written || saved === written + 1, `${saved} strokes after the kill`);
      t.diagnostic(
        `the stroke in flight at the last kill was ${saved === written ? 'lost' : 'kept'}`,
      );
      assert.equal((await app.inkPage(where.page)).records, saved);
      await openLecture(app, where);
      await shot(app, '6-after-the-kills');
    });
  });
});

test("the page's process ends: the page is loaded again and opens the lecture", async (t) => {
  await withDataDir(async (dir) => {
    let at: Place | undefined;
    const app = await App.start(dir);
    try {
      at = await createCourse(app, COURSE);
      await writeStroke(t, app, at, 0.3);
      // Let what the page still writes about the stroke and the place come first.
      await new Promise((resolve) => setTimeout(resolve, 1_500));
      // Without the recovery the window stayed blank, and only a new start of the app helped.
      await app.crashPage();
    } finally {
      await app.stop();
    }
    const where = at;
    await withApp(dir, async (again) => {
      assert.deepEqual(await place(again), where);
      assert.equal(await strokes(again, where), 1);
    });
  });
});

test('undoing the stroke that made a page takes the page away and leaves the view', async (t) => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      const at = await createCourse(app, COURSE);
      const kind = await pointerKind(t);
      const pages = async () =>
        (await app.core<PageList>('page.list', { course: at.course, section: at.section })).pages;
      // Scroll down until the top of page 1 is gone and the empty page after it is on screen.
      const stage = await app.onPage([{ x: 0.5, y: 0.3 }]);
      for (let i = 0; i < 3; i++) await app.session.wheel(stage[0] as Point, 500);
      const sheets = () =>
        app.session.execute<{ x: number; y: number; width: number; height: number }[]>(
          `return [...document.querySelectorAll('.stage [data-sheet]')]
             .map((sheet) => sheet.getBoundingClientRect())
             .map((r) => ({ x: r.x, y: r.y, width: r.width, height: r.height }))
             .sort((a, b) => a.y - b.y);`,
        );
      const view = () =>
        app.session.execute<string>(
          `return document.querySelector('.stage > div').style.transform;`,
        );
      const [first, second] = await waitFor('the scrolled pages', sheets, (list) =>
        Boolean(list[0] && list[1] && list[0].y < 0 && list[1].y + 80 < 800),
      );
      assert.ok(first && second);

      // The first stroke on it makes it page 2.
      const y = second.y + 40;
      await app.session.stroke(
        kind,
        [0.2, 0.4, 0.6, 0.8].map((f, i) => ({
          x: second.x + f * second.width,
          y: y + (i % 2) * 6,
        })),
      );
      const made = await waitFor('page 2', pages, (list) => list.length === 2);
      assert.equal(made[1]?.strokes, 1);
      const before = await view();

      // Undo: the page is gone again. The core names page 1 (the last page of the lecture);
      // the editor keeps showing the empty page that stands for page 2 and does not jump to
      // the top of page 1.
      await app.act('edit.undo');
      await waitFor('page 2 to go', pages, (list) => list.length === 1);
      assert.equal((await pages())[0]?.id, at.page);
      await waitFor('the layout', sheets, (list) => list.length === 2);
      assert.equal(await view(), before);

      // Redo brings page 2 back with its stroke, under the same id.
      await app.act('edit.redo');
      const again = await waitFor('page 2 again', pages, (list) => list.length === 2);
      assert.deepEqual([again[1]?.id, again[1]?.strokes], [made[1]?.id, 1]);
      await shot(app, '7-page-two-after-undo-and-redo');
    }),
  );
});

test('core events reach the screens over the channel', async () => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      // Another session creates a course while the library is open: the list shows it without
      // a reload, so `library_changed` travelled core → Channel → TauriBackend.events → screen.
      const { session } = await app.core<{ session: string }>('session.open');
      const ids = await app.session.execute<string[]>(
        `const alphabet = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
         const id = () => {
           const bytes = crypto.getRandomValues(new Uint8Array(16));
           const ms = BigInt(Date.now());
           for (let i = 0; i < 6; i++) bytes[i] = Number((ms >> BigInt(8 * (5 - i))) & 0xffn);
           bytes[6] = 0x70 | (bytes[6] & 0x0f);
           bytes[8] = 0x80 | (bytes[8] & 0x3f);
           let n = 0n;
           for (const b of bytes) n = (n << 8n) | BigInt(b);
           let text = '';
           for (let i = 0; i < 26; i++) text = alphabet[Number((n >> BigInt(5 * i)) & 31n)] + text;
           return text;
         };
         return [id(), id()];`,
      );
      await app.core('course.create', { session, id: ids[0], section: ids[1], title: 'Analysis' });
      await waitFor(
        'the new course on the open library screen',
        () => app.session.execute<string>('return document.body.innerText;'),
        (body) => body.includes('Analysis') && !body.includes('No courses yet'),
      );

      // A reload ends the window's sessions (the shell releases them when the page starts).
      await app.session.execute('location.reload();');
      await waitFor(
        'the reloaded window to lose its old session',
        async () => {
          try {
            await app.core('edit.undo', { session });
            return '';
          } catch (error) {
            return String(error);
          }
        },
        (reason) => reason.includes('error.session_unknown'),
      );
      await app.waitForScreen();
    }),
  );
});

test('the WebKit web process paints on the CPU and keeps its storage in the data directory', async () => {
  // On R1 (Intel Iris Xe, WebKitGTK 2.54.4) painting on the GPU drew the page in shifted pieces
  // (14 December 2026). The app sets WEBKIT_SKIA_ENABLE_CPU_RENDERING=1 first in `main`, and the
  // web process it starts later inherits it; its /proc environ is the one at its start.
  await withDataDir((dir) =>
    withApp(dir, async () => {
      const ours = `PAIGARES_DATA_DIR=${dir}`;
      const env = await waitFor('the web process of this app', async () => {
        for (const entry of readdirSync('/proc')) {
          if (!/^\d+$/.test(entry)) continue;
          try {
            if (!readFileSync(`/proc/${entry}/cmdline`, 'utf8').includes('WebKitWebProcess'))
              continue;
            const vars = readFileSync(`/proc/${entry}/environ`, 'utf8').split('\0');
            if (vars.includes(ours)) return vars;
          } catch {
            // The process ended, or is not ours to read.
          }
        }
        return undefined;
      });
      assert.ok(
        env?.includes('WEBKIT_SKIA_ENABLE_CPU_RENDERING=1'),
        'the web process was started without WEBKIT_SKIA_ENABLE_CPU_RENDERING=1',
      );
      // WebKit's own storage stays inside the data directory, never in the installed app's.
      assert.ok(
        env?.includes(`XDG_DATA_HOME=${join(dir, 'webkit-data')}`),
        'WebKit keeps its storage outside the data directory',
      );
    }),
  );
});

test('the Linux pen helper follows its setting in the editor', async () => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      const status = () =>
        app.session.executeAsync<{ backend: string; enabled: boolean; forcedOff: boolean }>(
          `return window.__TAURI_INTERNALS__.invoke('plugin:paigares-pen|status');`,
        );
      // The plugin is registered and the window may call it (capabilities/linux-pen.json).
      assert.deepEqual([(await status()).enabled, (await status()).forcedOff], [true, false]);
      await createCourse(app, COURSE);
      // "Linux-Stifthelfer: Aus" reaches the editor as a `prefs_changed` event; its source
      // unsubscribes and switches the native helper off. "Automatisch" switches it on again.
      await app.core('prefs.set', { pen_helper: 'off' });
      await waitFor('the helper to switch off', status, (s) => !s.enabled);
      await app.core('prefs.set', { pen_helper: 'auto' });
      await waitFor('the helper to switch on', status, (s) => s.enabled);
    }),
  );
});

test('the pen helper measures its clock once: a lecture opened again subscribes without pings', async () => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      // Count what the UI asks of the pen plugin, from the library on. Tauri's `invoke` cannot
      // be replaced; on Linux it sends each command with `fetch` to ipc://localhost/<command>.
      await app.session.execute(
        `const send = window.fetch;
         const prefix = 'ipc://localhost/' + encodeURIComponent('plugin:paigares-pen|');
         window.__penCalls = [];
         window.fetch = function (input, init) {
           const url = String(input instanceof Request ? input.url : input);
           if (url.startsWith(prefix)) window.__penCalls.push(url.slice(prefix.length));
           return send.call(this, input, init);
         };
         return true;`,
      );
      const penCalls = (name: string) =>
        app.session.execute<number>(
          `return window.__penCalls.filter((c) => c === arguments[0]).length;`,
          name,
        );

      // The first editor: status, switching on, 8 pings for the clock offset, subscribe.
      const at = await createCourse(app, COURSE);
      await waitFor(
        'the first subscription',
        () => penCalls('subscribe'),
        (n) => n === 1,
      );
      assert.equal(await penCalls('now'), 8);

      // Back to the course and into the lecture again, well within 30 s: a new editor with a
      // new source, which finds the offset and subscribes at once.
      await app.act('nav.back');
      await waitFor(
        'the course screen',
        () => app.route(),
        (r) => r === `/course/${at.course}`,
      );
      await app.pressHref(`/lecture/${at.section}`);
      await place(app);
      await app.editorReady();
      await waitFor(
        'the second subscription',
        () => penCalls('subscribe'),
        (n) => n === 2,
      );
      assert.equal(await penCalls('now'), 8);
      assert.equal(await penCalls('unsubscribe'), 1);
    }),
  );
});

test('fingers that lift from the touchpad let the page roll out', async () => {
  await withDataDir((dir) =>
    withApp(dir, async (app) => {
      // The channel the editor hands the pen plugin: its number is in the body of `subscribe`.
      await app.session.execute(
        `const send = window.fetch;
         const at = 'ipc://localhost/' + encodeURIComponent('plugin:paigares-pen|subscribe');
         window.fetch = function (input, init) {
           const url = String(input instanceof Request ? input.url : input);
           if (url.startsWith(at)) {
             const body = init.body;
             const text = typeof body === 'string' ? body : new TextDecoder().decode(body);
             window.__penChannel = Number(/__CHANNEL__:(\\d+)/.exec(text)[1]);
           }
           return send.call(this, input, init);
         };
         return true;`,
      );
      await createCourse(app, COURSE);
      await waitFor(
        'the subscription',
        () => app.session.execute<number>(`return window.__penChannel ?? 0;`),
        (n) => n > 0,
      );
      // Two fingers scroll by 14 px every 10 ms and lift: the plugin says so on the channel.
      const [lifted, rested] = await app.session.executeAsync<[number, number]>(
        `return (async () => {
           const sheet = document.querySelector('[data-sheet]');
           const top = () => sheet.getBoundingClientRect().top;
           const wait = (ms) => new Promise((done) => setTimeout(done, ms));
           const on = document.elementFromPoint(500, 400);
           for (let i = 0; i < 25; i++) {
             on.dispatchEvent(new WheelEvent('wheel', {
               deltaY: 14, clientX: 500, clientY: 400, bubbles: true, cancelable: true,
             }));
             await wait(10);
           }
           const tauri = window.__TAURI_INTERNALS__;
           const now = await tauri.invoke('plugin:paigares-pen|now');
           tauri.runCallback(window.__penChannel, { message: [1, 7, 0, 0, 0, now, now, 0], index: 0 });
           await new Promise((done) => requestAnimationFrame(done));
           const from = top();
           await wait(1500);
           return [from, top()];
         })();`,
      );
      assert.ok(rested < lifted - 60, `rolled from ${lifted} to ${rested}`);
    }),
  );
});

type Pixels = (x: number, y: number) => [number, number, number];

/**
 * The colours of a PNG (8 bits per channel, RGB or RGBA, not interlaced: what WebKitWebDriver's
 * screenshots are). Our own few lines instead of an image package.
 */
function pngPixels(png: Buffer): Pixels {
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  const [depth, colour, , , interlace] = png.subarray(24, 29);
  assert.ok(depth === 8 && (colour === 2 || colour === 6) && interlace === 0, 'a plain PNG');
  const bpp = colour === 6 ? 4 : 3;
  const chunks: Buffer[] = [];
  for (let at = 8; at < png.length;) {
    const size = png.readUInt32BE(at);
    if (png.toString('latin1', at + 4, at + 8) === 'IDAT') {
      chunks.push(png.subarray(at + 8, at + 8 + size));
    }
    at += 12 + size;
  }
  const raw = inflateSync(Buffer.concat(chunks));
  const stride = width * bpp;
  const lines: Buffer[] = [];
  let prev = Buffer.alloc(stride);
  for (let row = 0; row < height; row++) {
    const start = row * (stride + 1);
    const filter = raw[start] ?? 0;
    const line = Buffer.from(raw.subarray(start + 1, start + 1 + stride));
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? (line[i - bpp] ?? 0) : 0;
      const b = prev[i] ?? 0;
      const c = i >= bpp ? (prev[i - bpp] ?? 0) : 0;
      const p = a + b - c;
      const paeth =
        Math.abs(p - a) <= Math.abs(p - b) && Math.abs(p - a) <= Math.abs(p - c)
          ? a
          : Math.abs(p - b) <= Math.abs(p - c)
            ? b
            : c;
      const add = [0, a, b, (a + b) >> 1, paeth][filter] ?? 0;
      line[i] = ((line[i] ?? 0) + add) & 0xff;
    }
    lines.push(line);
    prev = line;
  }
  return (x, y) => {
    const line = lines[Math.min(height - 1, Math.max(0, Math.round(y)))];
    const px = Math.min(width - 1, Math.max(0, Math.round(x))) * bpp;
    return [line?.[px] ?? 0, line?.[px + 1] ?? 0, line?.[px + 2] ?? 0];
  };
}

/** The colour of one pixel of a PNG. */
function pngPixel(png: Buffer, x: number, y: number): [number, number, number] {
  return pngPixels(png)(x, y);
}

/**
 * Whether the first slide of the demo deck is drawn at the top of the editor's page: its teal
 * band (46, 112, 107), which pdf.js paints. Paper, light or dark, is grey there.
 */
async function slideDrawn(app: App): Promise<{ drawn: boolean; rgb: number[] }> {
  const box = await app.session.execute<{ x: number; y: number; width: number }>(
    `const r = document.querySelector('.stage').getBoundingClientRect();
     return { x: r.x, y: r.y, width: r.width };`,
  );
  const scale = await app.session.execute<number>('return devicePixelRatio;');
  const [r, g, b] = pngPixel(
    await app.session.screenshot(),
    (box.x + box.width / 2) * scale,
    (box.y + 10) * scale,
  );
  return { drawn: g - r > 40 && b - r > 35 && Math.abs(g - b) < 30, rgb: [r, g, b] };
}

interface SlideList {
  pages: { id: string; background?: { blob: string; page: number } | null }[];
}

// Review of PR 100, finding 14: no test imported a PDF in the real app, so pdf.js under the
// app's CSP, the reads through the app's IPC and WebKitGTK were unproven.
test('a PDF chosen in the editor becomes slides that are drawn, also after a restart', async () => {
  await withDataDir(async (dir) => {
    const pdf = join(dir, 'Folien.pdf');
    writeFileSync(pdf, slidePdf(3));
    let at: Place | undefined;
    const first = await App.start(dir, { PAIGARES_TEST_PDF: pdf });
    try {
      at = await createCourse(first, COURSE);
      const where = at;
      assert.equal((await slideDrawn(first)).drawn, false, 'an empty page before the import');
      // "+" opens the file dialog, which the test's file answers (crates/app, PICK_PDF_ENV).
      await first.act('insert.sheet');
      const list = await waitFor(
        'three slide pages in the core',
        () => first.core<SlideList>('page.list', { course: where.course, section: where.section }),
        (l) => l.pages.length === 3 && l.pages.every((p) => p.background),
        30_000,
      );
      // The first slide went onto the lecture's blank first page.
      assert.equal(list.pages[0]?.id, where.page);
      assert.deepEqual(
        list.pages.map((p) => p.background?.page),
        [1, 2, 3],
      );
      // pdf.js read the file through the app's IPC and draws the slide into the page.
      await waitFor(
        'the slide on the page',
        () => slideDrawn(first),
        (s) => s.drawn,
        30_000,
      );
      await shot(first, '9-a-slide-after-the-import');
      await first.quit();
    } finally {
      await first.stop();
    }
    const where = at;
    // Without the file and without the dialog: the slide comes from the blob store.
    removeDir(pdf);
    await withApp(dir, async (app) => {
      await openLecture(app, where);
      const list = await app.core<SlideList>('page.list', {
        course: where.course,
        section: where.section,
      });
      assert.equal(list.pages.length, 3);
      await waitFor(
        'the slide after a restart',
        () => slideDrawn(app),
        (s) => s.drawn,
        30_000,
      );
      await shot(app, '10-a-slide-after-a-restart');
    });
  });
});

/**
 * Puts the `count` pages of `pdf` into a new course and exports page `which` as a PNG: the file,
 * and the formats in which the window encoded the slide.
 */
async function exportedPage(
  pdf: Uint8Array,
  count: number,
  which: number,
): Promise<{ png: Buffer; encoded: string[] }> {
  const dir = freshDataDir();
  const file = join(dir, 'Folien.pdf');
  writeFileSync(file, pdf);
  const app = await App.start(dir, { PAIGARES_TEST_PDF: file });
  try {
    const at = await createCourse(app, COURSE);
    await app.act('insert.sheet');
    await waitFor(
      'the slide pages in the core',
      () => app.core<SlideList>('page.list', { course: at.course, section: at.section }),
      (l) => l.pages.length === count && l.pages.every((p) => p.background),
      30_000,
    );
    await app.core('prefs.set', { export_format: 'png' });
    // The save dialog is the system's, which a test cannot press: its answer is a file in
    // memory, as in the web UI, and the file that would go to the download is kept here.
    await app.session.execute(
      `const send = window.fetch;
       window.fetch = function (input, init) {
         const url = String(input instanceof Request ? input.url : input);
         if (url === 'ipc://localhost/call' && String(init?.body).includes('"export.choose"')) {
           const { name } = JSON.parse(init.body).args;
           const file = name + '.png';
           const answer = { choice: 'target', target: { kind: 'memory', name: file }, name: file };
           return Promise.resolve(new Response(JSON.stringify(answer), {
             headers: { 'Tauri-Response': 'ok', 'Content-Type': 'application/json' },
           }));
         }
         return send.call(this, input, init);
       };
       const url = URL.createObjectURL;
       URL.createObjectURL = function (blob) { window.__exported = blob; return url.call(this, blob); };
       HTMLAnchorElement.prototype.click = function () {};
       window.__encoded = [];
       const toBlob = HTMLCanvasElement.prototype.toBlob;
       HTMLCanvasElement.prototype.toBlob = function (done, type, quality) {
         return toBlob.call(this, (blob) => {
           window.__encoded.push((blob?.type ?? 'nothing') + ' ' + (blob?.size ?? 0));
           done(blob);
         }, type, quality);
       };
       return true;`,
    );
    await app.act('more.open');
    await app.act('export.open');
    // One page is one PNG: the others are left out.
    await waitFor(
      'the pages to choose from',
      () =>
        app.session.execute<number>(
          `const pages = [...document.querySelectorAll('dialog [data-thumb]')];
           if (pages.length === ${count}) for (const [i, p] of pages.entries())
             if (i !== ${which - 1} && p.getAttribute('aria-checked') === 'true') p.click();
           return pages.length;`,
        ),
      (n) => n === count,
    );
    await app.act('export.run');
    const base64 = await waitFor(
      'the exported file',
      () =>
        app.session.executeAsync<string>(
          `if (!window.__exported) return '';
           const reader = new FileReader();
           await new Promise((done) => { reader.onload = done; reader.readAsDataURL(window.__exported); });
           return String(reader.result).split(',')[1];`,
        ),
      (file) => file !== '',
      30_000,
    );
    await waitFor(
      'the message of the export',
      () =>
        app.session.execute<string>(`return document.querySelector('.toast')?.innerText ?? '';`),
      (text) => text.includes('Image saved'),
    );
    const encoded = await app.session.execute<string[]>('return window.__encoded;');
    return { png: Buffer.from(base64 ?? '', 'base64'), encoded };
  } finally {
    await app.stop();
    removeDir(dir);
  }
}

/** The band at the top of an exported demo slide, as in `slideDrawn`; a frame is grey and white. */
function assertBand(png: Buffer): void {
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1654, 2339]);
  const [r, g, b] = pngPixel(png, 827, 20);
  assert.ok(g - r > 40 && b - r > 35 && Math.abs(g - b) < 30, `the band is ${r}, ${g}, ${b}`);
}

// The core reads no PDF: an exported slide is a picture only when the window hears the job ask
// for it, draws it with pdf.js in WebKitGTK and hands it over (docs/api/test3.md §3). The core
// draws a grey frame otherwise.
test('an exported page shows its slide, drawn by the window', async () => {
  const { png, encoded } = await exportedPage(slidePdf(3), 3, 1);
  writeFileSync(join(SHOTS, '11-an-exported-slide.png'), png);
  assertBand(png);
  assert.equal(encoded.length, 1, encoded.join(', '));
  assert.match(encoded[0] ?? '', /^image\/png /);
});

// A photo goes to the core as the JPEG WebKitGTK writes, which the core reads with its own
// decoder and refuses when it is not what it takes (crates/export/src/picture.rs).
test('an exported slide with a photo went to the core as a JPEG', async () => {
  const { png, encoded } = await exportedPage(photoPdf(), 2, 2);
  writeFileSync(join(SHOTS, '12-an-exported-photo.png'), png);
  assertBand(png);
  assert.equal(encoded.length, 2, encoded.join(', '));
  assert.match(encoded[1] ?? '', /^image\/jpeg /);
  // The grain below the band: next to each other light and dark, where a frame would be white.
  const reds = [300, 340, 380, 420, 460, 500].map((x) => pngPixel(png, x, 500)[0]);
  assert.ok(Math.max(...reds) - Math.min(...reds) > 30, `the photo is ${reds.join(', ')}`);
});

interface Held {
  courses: {
    id: string;
    title: string;
    sections: { id: string; pages: { id: string; strokes: string[] }[] }[];
  }[];
  trash: unknown[];
}

/** Everything a core holds: courses, lectures, pages and strokes by their ids, and the trash. */
async function held(app: App): Promise<Held> {
  const library = await app.core<{ courses: { id: string; title: string }[] }>('library.list');
  const courses: Held['courses'] = [];
  // By id: the library lists the newest change first, and each device has its own.
  for (const { id, title } of library.courses.sort((a, b) => (a.id < b.id ? -1 : 1))) {
    const course = await app.core<{ sections: { id: string }[] }>('course.get', { course: id });
    const sections = [];
    for (const section of course.sections) {
      const at = { course: id, section: section.id };
      const pages = [];
      for (const page of (await app.core<PageList>('page.list', at)).pages) {
        pages.push({ id: page.id, strokes: (await app.inkPage(page.id)).strokes });
      }
      sections.push({ id: section.id, pages });
    }
    courses.push({ id, title, sections });
  }
  const trash = await app.core<{ items: { target: unknown }[] }>('trash.list');
  return { courses, trash: trash.items.map((item) => item.target) };
}

/** Waits until both cores hold the same and `accept` likes it; answers what they hold. */
async function agreed(
  what: string,
  one: App,
  other: App,
  accept: (both: Held) => boolean,
): Promise<Held> {
  const [both] = await waitFor(
    `both devices to hold the same: ${what}`,
    async () => [await held(one), await held(other)] as const,
    ([a, b]) => isDeepStrictEqual(a, b) && accept(a),
    40_000,
  );
  return both;
}

/** The ids of all strokes on the first page of the course's first lecture. */
function inkOf(what: Held, at: Place): string[] {
  const course = what.courses.find((c) => c.id === at.course);
  return course?.sections[0]?.pages.find((p) => p.id === at.page)?.strokes ?? [];
}

/** Waits until the window draws the stroke that {@link strokePoints} makes at `row`. */
async function waitForInk(app: App, row: number): Promise<void> {
  const scale = await app.session.execute<number>('return devicePixelRatio;');
  const points = await strokePoints(app, row);
  // Both ends: the line between them is smoothed and misses the points of the pointer.
  const ends = [points.at(0), points.at(-1)].filter((p) => p !== undefined);
  await waitFor(`ink on the screen at ${row}`, async () => {
    const at = pngPixels(await app.session.screenshot());
    // Dark ink within 3 px of each; the paper and its grid are light.
    return ends.every(({ x, y }) =>
      [-3, -2, -1, 0, 1, 2, 3].some((dy) =>
        [-3, -2, -1, 0, 1, 2, 3].some(
          (dx) => Math.max(...at((x + dx) * scale, (y + dy) * scale)) < 110,
        ),
      ),
    );
  });
}

/** Einstellungen from the ⋮ of the screen, with the section Heimserver loaded. */
async function openHomeServer(app: App): Promise<void> {
  await app.act('more.open');
  await app.pressItem('Settings');
  await waitFor(
    'the section Home server',
    () => app.text(),
    (text) => /Home server\n+(Not connected|Connected)/.test(text),
  );
}

/** Sends the filled form of "Connect to home server" and goes on to the courses. */
async function connectHomeServer(app: App): Promise<void> {
  // The address is checked when its field is left; then the button names who answered.
  await app.press(`Connect to ${HomeServer.NAME}`);
  await waitFor(
    'the connection',
    () => app.text(),
    (text) => text.includes(`Connected to ${HomeServer.NAME}`),
  );
  await app.press('Go to courses');
}

async function waitForServer(app: App, state: 'connected' | 'offline'): Promise<void> {
  await waitFor(
    `the home server to be ${state}`,
    () => app.core<{ state: string }>('server.status'),
    (status) => status.state === state,
  );
}

// Issue 65. `crates/server/tests/app_sync.rs` shows the same with two cores; here it is the app
// itself on both ends of the real server, through the screens a person uses: two devices, each
// with its own data directory and D-Bus session.
test('two apps synchronise over a home server: slides, writing, both offline, and the trash', async (t) => {
  const kind = await pointerKind(t);
  t.diagnostic(`writing with: ${kind}`);
  const dirs = { server: freshDataDir(), laptop: freshDataDir(), tablet: freshDataDir() };
  const cleanUp: (() => Promise<void>)[] = [];
  try {
    const server = await HomeServer.start(dirs.server, join(SHOTS, 'home-server.log'));
    cleanUp.push(() => server.stop());
    await server.cli('user', 'add', '--name', 'Test');
    // The file the first device's "+" picks (crates/app, PICK_PDF_ENV).
    const pdf = join(dirs.laptop, 'Folien.pdf');
    mkdirSync(dirs.laptop, { recursive: true });
    writeFileSync(pdf, slidePdf(3));
    const device = async (dir: string): Promise<App> => {
      const bus = await SessionBus.start();
      cleanUp.push(() => bus.stop());
      const app = await App.start(dir, {
        DBUS_SESSION_BUS_ADDRESS: bus.address,
        PAIGARES_TEST_PDF: pdf,
      });
      cleanUp.push(() => app.stop());
      return app;
    };
    const laptop = await device(dirs.laptop);
    const tablet = await device(dirs.tablet);

    // The first device: the server's address and the code of `paigares pair`, typed.
    const [code = ''] = (await server.cli('pair')).split('\n');
    await openHomeServer(laptop);
    await laptop.press('Connect to home server');
    await laptop.fill('Address', server.url);
    await laptop.fill('Code', code);
    await connectHomeServer(laptop);

    // It has a course with slides and two strokes before the second device joins. The PDF
    // goes to the home server beside the documents (ADR-0051).
    const at = await createCourse(laptop, COURSE);
    await laptop.act('insert.sheet');
    await waitFor(
      'three slide pages on the first device',
      () => laptop.core<SlideList>('page.list', { course: at.course, section: at.section }),
      (l) => l.pages.length === 3 && l.pages.every((p) => p.background),
      30_000,
    );
    await waitFor(
      'the slide on the first device',
      () => slideDrawn(laptop),
      (s) => s.drawn,
      30_000,
    );
    // The result toast lies over the lower part of the screen: closed, as its ✕ does.
    await laptop.session.execute(
      `document.querySelector('.toast button:last-of-type')?.click(); return true;`,
    );
    await waitFor(
      'the import toast to close',
      () => laptop.session.execute<number>(`return document.querySelectorAll('.toast').length;`),
      (n) => n === 0,
    );
    await writeStroke(t, laptop, at, 0.1);
    await writeStroke(t, laptop, at, 0.15);

    // The second device: the first one copies the pairing link, and it is pasted here.
    await openHomeServer(laptop);
    await laptop.press('Pair another device');
    // The button waits for the code before it copies.
    await waitFor('the pairing code', () =>
      laptop.session.find('[data-action="pair.link.copy"][aria-disabled="false"]'),
    );
    await laptop.act('pair.link.copy');
    await waitFor(
      'the link to be copied',
      () => laptop.text(),
      (text) => text.includes('Pairing link copied'),
    );
    await shot(laptop, '13-pair-another-device');
    await openHomeServer(tablet);
    await tablet.press('Connect to home server');
    await tablet.session.keys(CONTROL, 'v');
    await shot(tablet, '14-the-pasted-link');
    await connectHomeServer(tablet);
    await laptop.press('Close');
    await laptop.act('nav.back');
    await laptop.editorReady();

    // The course arrives with its ink; the second device opens it and shows the strokes.
    await agreed('the first course', laptop, tablet, (all) => inkOf(all, at).length === 2);
    await tablet.pressHref(`/course/${at.course}`);
    await tablet.pressHref(`/lecture/${at.section}`);
    assert.deepEqual(await place(tablet), at);
    await tablet.editorReady();
    // The PDF came over the home server: the second device draws the slide under the ink,
    // in the lecture it has open, without a restart.
    await waitFor(
      'the slide on the second device',
      () => slideDrawn(tablet),
      (s) => s.drawn,
      60_000,
    );
    await shot(tablet, '14b-the-slide-on-the-second-device');
    await waitForInk(tablet, 0.1);
    await waitForInk(tablet, 0.15);

    // With the lecture open on both, each stroke appears on the other: in its core and drawn.
    await writeStroke(t, tablet, at, 0.2);
    await waitForInk(laptop, 0.2);
    await writeStroke(t, laptop, at, 0.25);
    await waitForInk(tablet, 0.25);
    const before = await agreed('four strokes', laptop, tablet, (h) => inkOf(h, at).length === 4);

    // The server is gone: both go on writing on the same page, and one adds a course.
    await server.stop();
    await waitForServer(laptop, 'offline');
    await waitForServer(tablet, 'offline');
    for (const row of [0.3, 0.35]) await writeStroke(t, laptop, at, row);
    for (const row of [0.4, 0.45]) await writeStroke(t, tablet, at, row);
    await tablet.act('nav.back');
    await tablet.act('nav.back');
    await tablet.act('more.open');
    await tablet.press('Create course');
    await tablet.fill('Course name', SECOND_COURSE);
    await tablet.session.keys(ENTER);
    const second = await place(tablet);
    await tablet.editorReady();
    await writeStroke(t, tablet, second, 0.2);
    const [here, there] = [await held(laptop), await held(tablet)];
    assert.deepEqual([here.courses.length, there.courses.length], [1, 2]);
    assert.deepEqual([inkOf(here, at).length, inkOf(there, at).length], [6, 6]);

    // It is back: both have every stroke of both, none twice, and the second course.
    await server.serve();
    const every = new Set([...inkOf(before, at), ...inkOf(here, at), ...inkOf(there, at)]);
    assert.equal(every.size, 8);
    const after = await agreed('all of it', laptop, tablet, (all) => inkOf(all, at).length === 8);
    assert.deepEqual(new Set(inkOf(after, at)), every);
    assert.deepEqual(
      after.courses.map((c) => c.title),
      [COURSE, SECOND_COURSE],
    );
    assert.deepEqual(inkOf(after, second), inkOf(there, second));
    await waitForInk(laptop, 0.4);
    await waitForInk(laptop, 0.45);
    await shot(laptop, '15-both-devices-ink-after-offline');
    await waitForServer(laptop, 'connected');
    await waitForServer(tablet, 'connected');

    // The second course goes to the trash on the one and is in the trash of the other, whose
    // open library loses it ...
    await laptop.act('nav.back');
    await laptop.act('nav.back');
    await waitFor(
      'the second course in the library',
      () => laptop.text(),
      (text) => text.includes(SECOND_COURSE),
    );
    await tablet.act('nav.back');
    await tablet.act('more.open');
    await tablet.press('Move course to trash');
    const trashed = await agreed('the trash', laptop, tablet, (all) => all.trash.length === 1);
    assert.deepEqual(trashed.trash, [{ kind: 'course', course: second.course }]);
    assert.deepEqual(
      trashed.courses.map((c) => c.id),
      [at.course],
    );
    await waitFor(
      'the second course to leave the library',
      () => laptop.text(),
      (text) => text.includes(COURSE) && !text.includes(SECOND_COURSE),
    );
    // ... which restores it, with its lecture and its stroke, for both.
    await laptop.act('more.open');
    await laptop.press('Trash');
    await laptop.press(`Restore “${SECOND_COURSE}”`);
    const restored = await agreed('the restored course', laptop, tablet, (all) => {
      return all.trash.length === 0 && all.courses.length === 2;
    });
    assert.deepEqual(restored, after);
    await waitFor(
      'the restored course in the library',
      () => tablet.text(),
      (text) => text.includes(SECOND_COURSE),
    );
    await shot(tablet, '16-restored-by-the-other-device');
  } finally {
    for (const stop of cleanUp.reverse()) await stop();
    Object.values(dirs).forEach(removeDir);
  }
});
