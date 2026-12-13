// Every screen and state of the Test 1 specs (docs/screens/{library,course,editor,settings,
// trash}.md, section "States"), each with the way to reach it from the demo data. A state's name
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

const compact = (size) => size.width < 600 || size.height < 480;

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

async function menuEntry(page, size, action) {
  const menu = compact(size) ? 'more.open' : 'view.menu';
  if (['view.pages', 'zoom.in', 'zoom.out', 'zoom.fit'].includes(action)) {
    await page.locator(`[data-action="${menu}"]`).click();
  } else {
    await page.locator('[data-action="more.open"]').click();
  }
  await page.locator(`[role="menu"] [data-action="${action}"]`).click();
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
      await page.locator('[data-action="pen.1"]').click();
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
  {
    screen: 'editor',
    name: 'editor-view',
    setup: async (page, size) => {
      await openLecture(page);
      await page.locator(`[data-action="${compact(size) ? 'more.open' : 'view.menu'}"]`).click();
    },
  },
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
    setup: async (page, size) => {
      await openLecture(page);
      await menuEntry(page, size, 'view.pages');
    },
  },
  {
    screen: 'editor',
    name: 'editor-toast',
    setup: async (page, size) => {
      await openLecture(page);
      await menuEntry(page, size, 'page.trash');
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
  { screen: 'settings', name: 'settings-ready', query: '?mock=demo#/settings', setup: async () => {} },
  {
    screen: 'settings',
    name: 'settings-pen',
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
