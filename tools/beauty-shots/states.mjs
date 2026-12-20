// Every screen and state of the specs (docs/screens/{library,course,editor,settings,trash,
// pdf-import}.md, section "States"), each with the way to reach it from the demo data. A state's name
// is the screenshot name of its spec. A few states the rounds asked for beyond the tables
// (course-rename-invalid from the spec's interaction table, the two Papierkorb menus) follow
// the same naming. Loading states use the specs' latency of 1500 ms and shoot before it ends.

const BOGUS = '00000000000000000000000000';

/** Opens a course of the library: by its row index, or by a pattern of its name. */
async function openCourse(page, which = 0) {
  if (which instanceof RegExp) await page.getByRole('link', { name: which }).first().click();
  else await page.locator('.screen-row').nth(which).click();
  await page.locator('[data-action="lecture.start"]').first().waitFor();
}

/** The demo course with one lecture and no ink (packages/api/src/demo.ts). */
const ONE_LECTURE = /^(Interkulturelle Kommunikation|Intercultural Communication)/;
/** The long demo course: 14 lectures. */
const LONG = /^(Programmieren|Programming)/;

/**
 * Waits until every sheet of the Kurs grid within the viewport shows its preview (sheets further
 * down are painted only when they come near).
 */
async function thumbsPainted(page) {
  await page.locator('[data-thumb]').first().waitFor();
  await page.waitForFunction(() =>
    [...document.querySelectorAll('[data-thumb]')].every((el) => {
      const r = el.getBoundingClientRect();
      const visible = r.bottom > 0 && r.top < innerHeight;
      return !visible || el.getAttribute('data-thumb') === 'ready';
    }),
  );
}

/** Opens the newest lecture's first shown page from the Kurs grid. */
async function openLecture(page, course = 0) {
  await openCourse(page, course);
  await page.locator('.grid-item').first().click();
  await page.locator('.stage canvas').first().waitFor();
  await page.waitForTimeout(300);
}

/** Draws a stroke with the mouse across the page, at fractions of the page area. */
async function stroke(page, points) {
  const box = await page.locator('.stage').boundingBox();
  const at = ([fx, fy]) => [box.x + fx * box.width, box.y + fy * box.width];
  const [x0, y0] = at(points[0]);
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  for (const p of points.slice(1)) {
    const [x, y] = at(p);
    await page.mouse.move(x, y, { steps: 6 });
  }
  await page.mouse.up();
}

async function lassoDemoInk(page) {
  await page.keyboard.press('l');
  await stroke(page, [
    [0.06, 0.08],
    [0.62, 0.08],
    [0.62, 0.4],
    [0.06, 0.4],
    [0.06, 0.08],
  ]);
  await page.locator('.selection[role="toolbar"]').waitFor();
}

/** The latency of the loading states (specs: `latency=1500`); shots wait less than this. */
const LATENCY = 1500;
const LOADING_SETTLE = 400;

/**
 * Loads `hash` again with a slow backend and waits less than one backend call, without waiting
 * for the screen: a state that renders nothing while it loads is captured as it is.
 */
async function reloadSlow(page, hash) {
  const url = new URL(page.url());
  url.search = `?mock=demo&latency=${LATENCY}`;
  url.hash = hash;
  await page.goto(url.toString(), { waitUntil: 'commit' });
  await page.waitForTimeout(LOADING_SETTLE);
}

/** Runs an entry of the editor's ⋮; until Test 3 it holds zoom and Seitenübersicht too. */
async function menuEntry(page, action) {
  await page.locator('[data-action="more.open"]').click();
  await page.locator(`[role="menu"] [data-action="${action}"]`).click();
}

/** Verbinden: types the address and lets the home server answer who it is. */
async function identify(page) {
  await page.locator('input').first().fill('http://127.0.0.1:8795');
  await page.locator('[data-action="pair.check"]').click();
  await page.locator('[data-action="pair.connect"]').waitFor();
}

/** Verbinden: address, code and the button; the scenario decides what the home server says. */
async function connect(page) {
  await identify(page);
  await page.locator('input').nth(1).fill('K7QM-4XPA');
  await page.locator('[data-action="pair.connect"]').click();
  await page.waitForTimeout(100);
}

/** Einstellungen: scrolls the section Heimserver into view once `action` is there. */
async function section(page, action) {
  const control = page.locator(`[data-action="${action}"]`).first();
  await control.waitFor();
  await control.evaluate((el) =>
    el.closest('section')?.scrollIntoView({ block: 'start', behavior: 'instant' }),
  );
}

/** "+" › PDF… in the editor, or ⋮ › Hinzufügen… › PDF… on a phone. */
async function choosePdf(page) {
  const plus = page.locator('.bar [data-action="insert.sheet"]');
  if (await plus.count()) await plus.click();
  else await menuEntry(page, 'insert.menu');
  await page.locator('[role="menu"] [data-action="insert.pdf"]').click();
}

/** Files dragged over the window, as the app's native side reports it (the mock stands in). */
async function hoverFile(page) {
  await page.evaluate(() => globalThis.paigaresMock.hoverFiles(true));
  await page.locator('.drop-hint').waitFor();
}

/** A deck of `pages` slides dropped on the window. */
async function dropDeck(page, pages = 30) {
  await page.evaluate(
    (n) => globalThis.paigaresMock.dropPdf('Folien_VL3.pdf', globalThis.paigaresMock.demoPdf(n)),
    pages,
  );
}

/** @type {{ screen: string, name: string, query?: string, allThemes?: boolean, settle?: number, only?: (size: { width: number, height: number }) => boolean, setup: (page: import('@playwright/test').Page, size: { width: number, height: number }) => Promise<void> }[]} */
export const STATES = [
  // Bibliothek
  { screen: 'library', name: 'library-ready', allThemes: true, setup: async () => {} },
  { screen: 'library', name: 'library-empty', query: '?mock=empty', setup: async () => {} },
  {
    screen: 'library',
    name: 'library-create',
    query: '?mock=empty',
    setup: async (page) => {
      await page.locator('[data-action="course.create"]').click();
    },
  },
  {
    screen: 'library',
    name: 'library-create-menu',
    setup: async (page) => {
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="course.create"]').click();
    },
  },
  {
    // Phones only: 915 minus a 330 px on-screen keyboard.
    screen: 'library',
    name: 'library-create-keyboard',
    query: '?mock=empty',
    only: (size) => size.width < 600,
    setup: async (page, size) => {
      await page.setViewportSize({ width: size.width, height: size.height - 330 });
      await page.locator('[data-action="course.create"]').click();
    },
  },
  {
    screen: 'library',
    name: 'library-menu',
    setup: async (page) => {
      await page.locator('[data-action="more.open"]').click();
    },
  },
  {
    screen: 'library',
    name: 'library-loading',
    query: `?mock=demo&latency=${LATENCY}`,
    settle: LOADING_SETTLE,
    setup: async () => {},
  },
  { screen: 'library', name: 'library-error', query: '?mock=fail', setup: async () => {} },

  // Kurs
  {
    screen: 'course',
    name: 'course-ready',
    allThemes: true,
    setup: async (page) => {
      await openCourse(page);
      await thumbsPainted(page);
    },
  },
  {
    // The painter held back: every sheet is plain paper (thumb.pending).
    screen: 'course',
    name: 'course-thumbs-pending',
    query: '?mock=demo&thumbs=hold',
    setup: async (page) => {
      await openCourse(page);
      await page.locator('[data-thumb="pending"]').first().waitFor();
    },
  },
  {
    // Vorlesung 3 of the first course has no ink: a blank sheet with the course's grid.
    screen: 'course',
    name: 'course-lecture-blank',
    setup: async (page) => {
      await openCourse(page);
      await page.getByRole('link', { name: /^(Vorlesung|Lecture) 3, / }).scrollIntoViewIfNeeded();
      await thumbsPainted(page);
    },
  },
  {
    screen: 'course',
    name: 'course-long',
    setup: async (page) => {
      await openCourse(page, LONG);
      await thumbsPainted(page);
    },
  },
  {
    screen: 'course',
    name: 'course-menu',
    setup: async (page) => {
      await openCourse(page);
      await thumbsPainted(page);
      await page.locator('[data-action="more.open"]').click();
    },
  },
  {
    screen: 'course',
    name: 'course-rename',
    setup: async (page) => {
      await openCourse(page);
      await thumbsPainted(page);
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="course.rename"]').click();
    },
  },
  {
    // Spec, Rename: Enter with an invalid (empty) name keeps the field open with a message.
    screen: 'course',
    name: 'course-rename-invalid',
    setup: async (page) => {
      await openCourse(page);
      await thumbsPainted(page);
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="course.rename"]').click();
      const field = page.getByRole('textbox').first();
      await field.fill('');
      await field.press('Enter');
    },
  },
  {
    screen: 'course',
    name: 'course-paper',
    setup: async (page) => {
      await openCourse(page);
      await thumbsPainted(page);
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="course.paper"]').click();
    },
  },
  {
    screen: 'course',
    name: 'course-empty',
    setup: async (page) => {
      // The demo course with one lecture; moving it to the trash empties the course.
      await openLecture(page, ONE_LECTURE);
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="lecture.trash"]').click();
      await page.locator('[data-action="lecture.start"]').first().waitFor();
      await page.locator('[data-action="more.open"]').focus();
    },
  },
  {
    // The course screen asks for its course after it mounts: open it with a slow backend.
    screen: 'course',
    name: 'course-loading',
    query: `?mock=demo&latency=${LATENCY}`,
    setup: async (page) => {
      await page.locator('.screen-row').first().click({ timeout: 4 * LATENCY });
      await page.waitForTimeout(LOADING_SETTLE);
    },
  },
  {
    screen: 'course',
    name: 'course-error',
    query: `?mock=demo#/course/${BOGUS}`,
    setup: async () => {},
  },

  // Editor
  { screen: 'editor', name: 'editor-ready', allThemes: true, setup: (page) => openLecture(page) },
  {
    screen: 'editor',
    name: 'editor-blank',
    setup: async (page) => {
      await openCourse(page);
      await page.locator('[data-action="lecture.start"]').first().click();
      await page.locator('.stage canvas').first().waitFor();
    },
  },
  {
    screen: 'editor',
    name: 'editor-redo',
    setup: async (page) => {
      await openLecture(page);
      await stroke(page, [
        [0.2, 0.45],
        [0.4, 0.47],
        [0.6, 0.43],
      ]);
      await page.waitForTimeout(200);
      await page.locator('[data-action="edit.undo"]').click();
      await page.locator('[data-action="edit.redo"]').waitFor();
    },
  },
  {
    screen: 'editor',
    name: 'editor-pen',
    setup: async (page) => {
      await openLecture(page);
      await page.locator('[data-action="pen.main"]').click();
    },
  },
  {
    // "+" (owner decision 2 of 19 December 2026): its menu under it.
    screen: 'editor',
    name: 'editor-insert',
    only: (size) => size.width >= 600,
    setup: async (page) => {
      await openLecture(page);
      await page.locator('[data-action="insert.sheet"]').click();
      await page.locator('[role="menu"]').waitFor();
    },
  },
  {
    // A slide under the ink: light paper also in the dark theme, a stroke over it.
    screen: 'editor',
    name: 'editor-slide',
    setup: async (page) => {
      await openLecture(page, ONE_LECTURE);
      await choosePdf(page);
      await page.locator('.toast').waitFor({ timeout: 15_000 });
      await page.locator('.toast .close').click();
      await stroke(page, [
        [0.1, 0.3],
        [0.2, 0.33],
        [0.3, 0.31],
        [0.4, 0.34],
      ]);
      await page.waitForTimeout(1200);
    },
  },
  {
    // The Textmarker's popover: tap it once to take it, once more to open its popover.
    screen: 'editor',
    name: 'editor-marker',
    setup: async (page) => {
      await openLecture(page);
      await page.locator('[data-action="pen.marker"]').click();
      await page.locator('[data-action="pen.marker"]').click();
      await page.getByRole('dialog').waitFor();
    },
  },
  {
    screen: 'editor',
    name: 'editor-eraser',
    setup: async (page) => {
      await openLecture(page);
      await page.locator('[data-action="tool.eraser"]').click();
      await page.locator('[data-action="tool.eraser"]').click();
    },
  },
  {
    screen: 'editor',
    name: 'editor-selection',
    setup: async (page) => {
      await openLecture(page);
      await lassoDemoInk(page);
    },
  },
  // No `editor-view` until Test 3: the bar has no Ansicht, and `editor-more` shows ⋮ with
  // Seitenübersicht and the zoom row (plan, "Ansicht bis Test 3").
  {
    screen: 'editor',
    name: 'editor-more',
    setup: async (page) => {
      await openLecture(page);
      await page.locator('[data-action="more.open"]').click();
    },
  },
  {
    screen: 'editor',
    name: 'editor-pages',
    settle: 600,
    setup: async (page) => {
      await openLecture(page);
      await menuEntry(page, 'view.pages');
    },
  },
  {
    screen: 'editor',
    name: 'editor-toast',
    setup: async (page) => {
      await openLecture(page);
      await menuEntry(page, 'page.trash');
      await page.getByRole('status').locator('p').waitFor();
    },
  },
  {
    screen: 'editor',
    name: 'editor-endless',
    setup: async (page) => {
      await openCourse(page);
      await page.locator('[data-action="more.open"]').click();
      await page.locator('[role="menu"] [data-action="course.paper"]').click();
      await page.getByRole('radio', { name: /Endlos|Endless/ }).check();
      await page.keyboard.press('Escape');
      await page.locator('.grid-item').first().click();
      await page.locator('.stage canvas').first().waitFor();
      await page.waitForTimeout(300);
    },
  },
  {
    screen: 'editor',
    name: 'editor-error',
    query: `?mock=demo#/course/${BOGUS}/lecture/${BOGUS}`,
    setup: async (page) => {
      await page.getByRole('alert').waitFor();
    },
  },

  // Einstellungen
  // PDF importieren (docs/screens/pdf-import.md, "States")
  {
    screen: 'pdf-import',
    name: 'pdf-import-menu-course',
    setup: async (page) => {
      await openCourse(page);
      await page.locator('[data-action="more.open"]').first().click();
      await page.locator('[role="menu"]').waitFor();
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-drop-editor',
    setup: async (page) => {
      await openLecture(page);
      await hoverFile(page);
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-drop-course',
    setup: async (page) => {
      await openCourse(page);
      await hoverFile(page);
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-drop-library',
    setup: async (page) => {
      await page.locator('.screen-row').first().waitFor();
      await hoverFile(page);
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-choose',
    setup: async (page) => {
      await page.locator('.screen-row').first().waitFor();
      await dropDeck(page, 30);
      await page.locator('.card [role="listbox"]').waitFor({ timeout: 15_000 });
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-progress',
    query: '?mock=pdf',
    settle: 0,
    setup: async (page) => {
      await openLecture(page);
      await choosePdf(page);
      // pdf.js reads the pages of the mock's deck in parallel, so the count moves fast; the card
      // stays at "Seite 30 von 30" while the core writes (1.5 s in this scenario).
      await page
        .locator('.card', { hasText: /(Seite|Page) \d+ (von|of) 30/ })
        .waitFor({ timeout: 20_000 });
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-done',
    setup: async (page) => {
      await openLecture(page);
      await choosePdf(page);
      await page.locator('.toast').waitFor({ timeout: 15_000 });
    },
  },
  {
    screen: 'pdf-import',
    name: 'pdf-import-no-text',
    query: '?mock=pdf-notext',
    setup: async (page) => {
      await openLecture(page);
      await choosePdf(page);
      await page.locator('.toast .detail').waitFor({ timeout: 15_000 });
    },
  },
  ...[
    ['pdf-import-too-large', 'pdf-large'],
    ['pdf-import-unreadable', 'pdf-corrupt'],
    ['pdf-import-encrypted', 'pdf-encrypted'],
    ['pdf-import-save-failed', 'pdf-savefail'],
    ['pdf-import-not-pdf', 'pdf-notpdf'],
  ].map(([name, scenario]) => ({
    screen: 'pdf-import',
    name,
    query: `?mock=${scenario}`,
    setup: async (page) => {
      await openLecture(page);
      await choosePdf(page);
      await page.locator('.card[role="alert"]').waitFor({ timeout: 15_000 });
    },
  })),
  {
    screen: 'pdf-import',
    name: 'pdf-import-several',
    setup: async (page) => {
      await openLecture(page);
      await page.evaluate(() => globalThis.paigaresMock.hoverFiles(false, 2));
      await page.locator('.card[role="alert"]').waitFor();
    },
  },
  { screen: 'settings', name: 'settings-ready', query: '?mock=demo#/settings', setup: async () => {} },
  {
    screen: 'settings',
    name: 'settings-pen',
    query: '?mock=demo#/settings',
    setup: async (page) => {
      await page.locator('.pen-row').nth(0).click();
    },
  },
  {
    screen: 'settings',
    name: 'settings-marker',
    query: '?mock=demo#/settings',
    setup: async (page) => {
      await page.locator('.pen-row').nth(1).click();
    },
  },
  {
    // Einstellungen shows the preferences the app loaded at start, so its loading state is the
    // start itself: reload with a slow backend and shoot before it answers.
    screen: 'settings',
    name: 'settings-loading',
    query: '?mock=demo#/settings',
    settle: 0,
    setup: (page) => reloadSlow(page, '#/settings'),
  },
  {
    screen: 'settings',
    name: 'settings-error',
    query: '?mock=fail#/settings',
    setup: async () => {},
  },

  // Koppeln (docs/screens/pair.md): Verbinden, Gerät koppeln and the section Heimserver. The
  // mock's home server is a scenario (`&server=`, packages/api/src/mock-server.ts).
  { screen: 'pair', name: 'pair-ready', query: '?mock=demo#/pair', setup: async () => {} },
  {
    screen: 'pair',
    name: 'pair-identity',
    query: '?mock=demo#/pair',
    setup: (page) => identify(page),
  },
  {
    screen: 'pair',
    name: 'pair-checking',
    query: `?mock=demo&latency=${LATENCY}#/pair`,
    settle: LOADING_SETTLE,
    setup: async (page) => {
      await page.locator('input').first().fill('http://127.0.0.1:8795');
      await page.locator('[data-action="pair.check"]').click();
    },
  },
  {
    screen: 'pair',
    name: 'pair-code-wrong',
    query: '?mock=demo&server=codewrong#/pair',
    setup: (page) => connect(page),
  },
  {
    screen: 'pair',
    name: 'pair-code-expired',
    query: '?mock=demo&server=codeexpired#/pair',
    setup: (page) => connect(page),
  },
  {
    screen: 'pair',
    name: 'pair-rate-limited',
    query: '?mock=demo&server=ratelimit#/pair',
    setup: (page) => connect(page),
  },
  {
    screen: 'pair',
    name: 'pair-unreachable',
    query: '?mock=demo&server=unreachable#/pair',
    setup: async (page) => {
      await page.locator('input').first().fill('http://127.0.0.1:8795');
      await page.locator('[data-action="pair.check"]').click();
      await page.locator('[data-action="pair.retry"]').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-insecure',
    query: '?mock=demo#/pair',
    setup: async (page) => {
      await page.locator('input').first().fill('http://192.168.1.5:8795');
      await page.locator('[data-action="pair.check"]').click();
      await page.locator('[aria-invalid="true"]').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-done',
    query: '?mock=demo#/pair',
    setup: async (page) => {
      await connect(page);
      await page.locator('[data-action="pair.done"]').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-section-none',
    query: '?mock=demo#/settings',
    setup: (page) => section(page, 'server.connect'),
  },
  {
    screen: 'pair',
    name: 'pair-section-ready',
    query: '?mock=demo&server=ok#/settings',
    setup: (page) => section(page, 'device.revoke'),
  },
  {
    // Offline after the device listed its devices once: the section keeps the list it last
    // saw, read-only, so the shot opens the connected section first.
    screen: 'pair',
    name: 'pair-offline',
    query: '?mock=demo&server=ok#/settings',
    setup: async (page) => {
      await section(page, 'device.revoke');
      await page.goto(new URL('/?mock=demo&server=offline#/settings', page.url()).toString());
      await section(page, 'pair.retry');
      await page.locator('.devices .device').first().waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-revoked',
    query: '?mock=demo&server=revoked#/settings',
    setup: (page) => section(page, 'server.connect'),
  },
  {
    screen: 'pair',
    name: 'pair-revoke',
    query: '?mock=demo&server=ok#/settings',
    setup: async (page) => {
      await section(page, 'device.revoke');
      await page.locator('[data-action="device.revoke"]').nth(1).click();
      await page.locator('dialog[open]').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-show',
    query: '?mock=demo&server=ok#/settings',
    setup: async (page) => {
      await section(page, 'device.pair');
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] .code').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-show-expired',
    query: '?mock=demo&server=shortcode#/settings',
    setup: async (page) => {
      await section(page, 'device.pair');
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] [data-action="pair.code.new"]').waitFor();
    },
  },
  {
    screen: 'pair',
    name: 'pair-loading',
    query: `?mock=demo&server=ok&latency=${LATENCY}#/settings`,
    settle: LOADING_SETTLE,
    setup: async (page) => {
      await section(page, 'device.pair');
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open]').waitFor();
    },
  },
  {
    // sheet.error: the device went offline after the section loaded. The mock cannot change
    // its scenario, so the call is made to fail in the page.
    screen: 'pair',
    name: 'pair-show-error',
    query: '?mock=demo&server=ok#/settings',
    setup: async (page) => {
      await section(page, 'device.pair');
      await page.evaluate(() => {
        const mock = globalThis.paigaresMock;
        const call = mock.call.bind(mock);
        mock.call = (name, args) =>
          name === 'server.pair_code' ? Promise.reject(new Error('offline')) : call(name, args);
      });
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] [data-action="pair.retry"]').waitFor();
    },
  },

  // Papierkorb
  { screen: 'trash', name: 'trash-ready', query: '?mock=demo#/trash', setup: async () => {} },
  { screen: 'trash', name: 'trash-empty', query: '?mock=empty#/trash', setup: async () => {} },
  {
    screen: 'trash',
    name: 'trash-confirm',
    query: '?mock=demo#/trash',
    setup: async (page) => {
      await page.locator('.screen-row [aria-haspopup="menu"]').first().click();
      await page.locator('[role="menu"] [data-action="trash.purge"]').click();
      await page.locator('dialog[open]').waitFor();
    },
  },
  {
    // The two menus of the screen: the header ⋮ and the row ⋮.
    screen: 'trash',
    name: 'trash-menu',
    query: '?mock=demo#/trash',
    setup: async (page) => {
      await page.locator('header [data-action="more.open"]').first().click();
      await page.locator('[role="menu"]').waitFor();
    },
  },
  {
    screen: 'trash',
    name: 'trash-row-menu',
    query: '?mock=demo#/trash',
    setup: async (page) => {
      await page.locator('.screen-row [aria-haspopup="menu"]').first().click();
      await page.locator('[role="menu"]').waitFor();
    },
  },
  {
    screen: 'trash',
    name: 'trash-loading',
    query: `?mock=demo&latency=${LATENCY}#/trash`,
    settle: LOADING_SETTLE,
    setup: async () => {},
  },
  { screen: 'trash', name: 'trash-error', query: '?mock=fail#/trash', setup: async () => {} },
];
