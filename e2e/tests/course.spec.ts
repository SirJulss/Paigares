// The Kurs screen (docs/screens/course.md, variant B) against the demo data
// (packages/api/src/demo.ts): undo after the trash and inside the paper popover (AC4, AC5, both
// failed before their fixes), the page previews (AC1, AC2, AC10), opening pages and lectures
// (AC8), the keyboard grid (AC6), the way back (AC9), ink written elsewhere (AC11), more than 50
// lectures (AC12) and the accessible names (AC13).

import { expect, test, type Locator, type Page } from '@playwright/test';
import { count, probe } from './editor-probe';

const FIRST = 'Theoretische Informatik';

type Mock = { call: (name: string, args: object) => Promise<unknown> };

/** Calls the page's MockBackend (`globalThis.paigaresMock`, src/lib/connect.ts). */
async function core<T>(page: Page, name: string, args: object): Promise<T> {
  return page.evaluate(
    async ([n, a]) =>
      (globalThis as unknown as { paigaresMock: Mock }).paigaresMock.call(n as string, a as object),
    [name, args] as const,
  ) as Promise<T>;
}

async function openCourse(page: Page, name = FIRST, query = '?mock=demo') {
  await page.goto(`/${query}`);
  await page.getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

const courseIdOf = (page: Page) => /#\/course\/([0-9A-Z]{26})/.exec(page.url())?.[1] ?? '';

/** The sections of the open course, numbers to ids, and the pages of one of them. */
async function lecture(page: Page, number: number) {
  const course = courseIdOf(page);
  const got = await core<{ sections: { id: string; number: number }[] }>(page, 'course.get', {
    course,
  });
  const section = got.sections.find((s) => s.number === number)?.id ?? '';
  const list = await core<{ pages: { id: string; number: number }[] }>(page, 'page.list', {
    course,
    section,
  });
  return { course, section, pages: list.pages.map((p) => p.id) };
}

const sheet = (page: Page, n: number, lecture = 8) =>
  page.getByRole('link', { name: `Seite ${n} von Vorlesung ${lecture}` });
const tile = (page: Page, n: number) =>
  page.getByRole('link', { name: new RegExp(`^Vorlesung ${n}, `) });

/**
 * Another window copies the first stroke of the page `from` onto the page `to` (an ink batch,
 * wire.ts: header of 36 bytes, then id, flags, length and the stroke of each record).
 */
async function writeElsewhere(page: Page, from: string, to: string) {
  await page.evaluate(
    async ([from, to]) => {
      const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
      const { session } = (await mock.call('session.open', {})) as { session: string };
      const source = (await mock.call('ink.page', { page: from })) as Uint8Array;
      const own = (await mock.call('ink.page', { page: to })) as Uint8Array;
      const view = new DataView(source.buffer, source.byteOffset);
      const length = view.getUint32(36 + 20, true);
      const out = new Uint8Array(36 + 24 + length);
      const put = new DataView(out.buffer);
      out.set(own.subarray(0, 24), 0);
      put.setUint32(32, 1, true);
      out.set(source.subarray(36, 52), 36);
      put.setUint32(36 + 20, length, true);
      out.set(source.subarray(36 + 24, 36 + 24 + length), 60);
      await mock.call('ink.add', { session, page: to, payload: out });
    },
    [from, to] as const,
  );
}

test.describe('Kurs: undo', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('AC5: Rückgängig in the toast brings the trashed course back', async ({ page }) => {
    await openCourse(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Kurs in den Papierkorb' }).click();
    const toast = page.getByRole('status');
    await expect(toast).toContainText(`„${FIRST}“ liegt im Papierkorb.`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Kurse');
    await expect(page.getByRole('link', { name: new RegExp(`^${FIRST}`) })).toHaveCount(0);
    await toast.getByRole('button', { name: 'Rückgängig' }).click();
    await expect(page.getByRole('link', { name: new RegExp(`^${FIRST}`) })).toBeVisible();
  });

  test('AC4: Ctrl+Z inside the paper popover undoes the paper change', async ({ page }) => {
    await openCourse(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Papier…' }).click();
    const dialog = page.getByRole('dialog');
    const [grid, lined] = ['Kariert 5 mm', 'Liniert'].map((name) =>
      dialog.getByRole('radio', { name }),
    ) as [Locator, Locator];
    await expect(grid).toBeChecked();
    await lined.click();
    await expect(lined).toBeChecked();
    // The focus is still inside the popover.
    await expect(lined).toBeFocused();
    await page.keyboard.press('Control+z');
    await expect(grid).toBeChecked();
    await page.keyboard.press('Control+Shift+z');
    await expect(lined).toBeChecked();
  });
});

test.describe('Kurs: page previews', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('AC1, AC13: the newest row shows the last pages, older lectures are tiles', async ({
    page,
  }) => {
    await openCourse(page);
    const list = page.getByRole('list', { name: 'Vorlesungen' });
    await expect(list).toBeVisible();
    const links = list.getByRole('link');
    const names = await links.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label')));
    expect(names.slice(0, 3)).toEqual([
      'Seite 1 von Vorlesung 8',
      'Seite 2 von Vorlesung 8',
      'Seite 3 von Vorlesung 8',
    ]);
    expect(names.slice(3).map((n) => n?.replace(/\d\d\.\d\d\.\d{4}/, 'DATE'))).toEqual([
      'Vorlesung 7, DATE, 5 Seiten',
      'Vorlesung 6, DATE, 4 Seiten',
      'Vorlesung 5, DATE, 6 Seiten',
      'Vorlesung 4, DATE, 2 Seiten',
      'Vorlesung 3, DATE, 1 Seite',
      'Vorlesung 2, DATE, 1 Seite',
      'Vorlesung 1, DATE, 2 Seiten',
    ]);
    // Over the newest row: its title and meta line, as text.
    const newest = list.locator('li').first();
    await expect(newest.getByText('Vorlesung 8', { exact: true })).toBeVisible();
    await expect(newest.getByText(/^\d\d\.\d\d\.\d{4}, 3 Seiten$/)).toBeVisible();
    // At 1280 px the three sheets take the first three of four columns.
    const boxes = await Promise.all([1, 2, 3].map((n) => sheet(page, n).boundingBox()));
    const v7 = await tile(page, 7).boundingBox();
    const v4 = await tile(page, 4).boundingBox();
    expect(Math.abs((boxes[0]?.x ?? 0) - (v7?.x ?? 99))).toBeLessThanOrEqual(0.5);
    expect(v4?.x ?? 0).toBeGreaterThan(boxes[2]?.x ?? 0);
    // The previews are painted.
    await expect(list.locator('[data-thumb="ready"]')).toHaveCount(10);
  });

  for (const width of [360, 412, 800, 1280, 1920]) {
    test(`AC2: one sheet size, and the newest row on the tile columns, at ${width} px`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 900 });
      await openCourse(page);
      const list = page.getByRole('list', { name: 'Vorlesungen' });
      await expect(list.locator('.sheet').first()).toBeVisible();
      const sheets = await list
        .locator('.sheet')
        .evaluateAll((els) => els.map((el) => el.getBoundingClientRect().toJSON() as DOMRect));
      const widths = sheets.map((r) => r.width);
      expect(Math.max(...widths) - Math.min(...widths)).toBeLessThanOrEqual(0.5);
      const columns = width < 600 ? 2 : width < 840 ? 3 : width < 1440 ? 4 : 5;
      const top = sheets[0]?.top ?? 0;
      const newest = sheets.filter((r) => Math.abs(r.top - top) < 1).map((r) => r.left);
      expect(newest).toHaveLength(Math.min(columns, 3));
      const below = sheets.filter((r) => r.top > top + 1).map((r) => r.left);
      for (const left of newest) {
        expect(Math.min(...below.map((l) => Math.abs(l - left)))).toBeLessThanOrEqual(0.5);
      }
      // AC14: every sheet is larger than a target.
      expect(Math.min(...widths)).toBeGreaterThan(48);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
        width,
      );
    });
  }

  test('AC10: pending, blank and loading sheets differ', async ({ page }) => {
    // Pending: the painter held back, the sheet is plain paper.
    await openCourse(page, FIRST, '?mock=demo&thumbs=hold');
    const blankTile = tile(page, 3);
    await expect(blankTile.locator('[data-thumb="pending"]')).toBeVisible();
    const pending = await blankTile.locator('.sheet').screenshot();
    // Blank: Vorlesung 3 has no ink; painted, it shows the course's grid.
    await openCourse(page);
    await expect(tile(page, 3).locator('[data-thumb="ready"]')).toBeVisible();
    const blank = await tile(page, 3).locator('.sheet').screenshot();
    expect(blank.equals(pending)).toBe(false);
    // Loading: a skeleton without paper.
    await page.goto('/?mock=demo&latency=1500');
    await page.getByRole('link', { name: new RegExp(`^${FIRST}`) }).click({ timeout: 10_000 });
    const loading = page.locator('[data-thumb="loading"]').nth(4);
    await expect(loading).toBeVisible();
    const shot = await loading.screenshot();
    expect(shot.equals(pending)).toBe(false);
    expect(shot.equals(blank)).toBe(false);
  });
});

test.describe('Kurs: opening and the way back', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('AC8: a page of the newest row opens that page, a tile its last page with ink', async ({
    page,
  }) => {
    await openCourse(page);
    const v8 = await lecture(page, 8);
    const v7 = await lecture(page, 7);
    await expect(sheet(page, 2)).toHaveAttribute('href', new RegExp(`${v8.pages[1]}$`));
    await sheet(page, 2).click();
    await expect(page).toHaveURL(new RegExp(`/lecture/${v8.section}/page/${v8.pages[1]}$`));
    await page.goBack();
    await expect(tile(page, 7)).toHaveAttribute('href', new RegExp(`${v7.pages.at(-1)}$`));
    await tile(page, 7).click();
    await expect(page).toHaveURL(new RegExp(`/lecture/${v7.section}/page/${v7.pages.at(-1)}$`));
  });

  test('AC6, AC9: one tab stop, arrow keys, Enter opens, focus comes back', async ({ page }) => {
    await openCourse(page);
    await expect(sheet(page, 3).locator('[data-thumb="ready"]')).toBeVisible();
    await page.locator('[data-action="nav.back"]').focus();
    await page.keyboard.press('Tab');
    await expect(page.locator('[data-action="lecture.start"]')).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(page.locator('[data-action="more.open"]')).toBeFocused();
    await page.keyboard.press('Tab');
    // The grid's one stop: the newest lecture's last page.
    await expect(sheet(page, 3)).toBeFocused();
    await page.keyboard.press('ArrowLeft');
    await expect(sheet(page, 2)).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(tile(page, 6)).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(tile(page, 2)).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await expect(tile(page, 6)).toBeFocused();
    await page.keyboard.press('End');
    await expect(tile(page, 1)).toBeFocused();
    await page.keyboard.press('Home');
    await expect(sheet(page, 1)).toBeFocused();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowRight');
    await expect(tile(page, 7)).toBeFocused();
    // Shift+Tab leaves the grid; Tab comes back to the item that had focus.
    await page.keyboard.press('Shift+Tab');
    await expect(page.locator('[data-action="more.open"]')).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(tile(page, 7)).toBeFocused();
    // Enter opens; Alt+← comes back with the focus on the tile.
    await page.keyboard.press('Enter');
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.keyboard.press('Alt+ArrowLeft');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(FIRST);
    await expect(tile(page, 7)).toBeFocused();
  });

  test('AC9: the scroll position comes back from the editor', async ({ page }) => {
    await page.setViewportSize({ width: 412, height: 700 });
    await openCourse(page);
    await tile(page, 1).scrollIntoViewIfNeeded();
    const scrolled = await page.evaluate(() => document.scrollingElement?.scrollTop ?? 0);
    expect(scrolled).toBeGreaterThan(200);
    await tile(page, 1).click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(FIRST);
    await expect
      .poll(() => page.evaluate(() => document.scrollingElement?.scrollTop ?? 0))
      .toBeCloseTo(scrolled, -1);
  });
});

test.describe('Kurs: ink written elsewhere', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('AC11: an ink event repaints nothing until the window gets focus again', async ({
    page,
    browserName,
  }) => {
    // In Playwright's WebKit the page itself raised a focus or visibility event within the 500 ms
    // (CI runner, 14 December 2026), so the deferred repaint ran early. Writing in a second window
    // is "später" in the plan's scope; Chromium keeps the rule tested.
    test.fixme(browserName === 'webkit', 'WebKit raises its own focus or visibility event');
    await openCourse(page);
    const target = sheet(page, 3);
    // Every preview near the viewport is painted, so nothing else is still on its way.
    await expect(page.locator('[data-thumb="ready"]')).toHaveCount(10);
    const v8 = await lecture(page, 8);
    const pixels = () => target.locator('canvas').evaluate((c: HTMLCanvasElement) => c.toDataURL());
    const before = await pixels();
    await page.evaluate(() => {
      const w = globalThis as unknown as { courseMutations: number };
      w.courseMutations = 0;
      new MutationObserver((records) => (w.courseMutations += records.length)).observe(
        document.querySelector('main') as Node,
        { subtree: true, childList: true, attributes: true, characterData: true },
      );
    });
    await writeElsewhere(page, v8.pages[0] ?? '', v8.pages[2] ?? '');
    await page.waitForTimeout(500);
    expect(await pixels()).toBe(before);
    expect(
      await page.evaluate(
        () => (globalThis as unknown as { courseMutations: number }).courseMutations,
      ),
    ).toBe(0);
    // The window gets focus again: the writing elsewhere is over, page 3 repaints once.
    await page.evaluate(() => dispatchEvent(new Event('focus')));
    await expect.poll(pixels).not.toBe(before);
  });

  // #52: `readings_changed` comes on the course's topic too, once per page a reader has read.
  test('a page that was read does not load the course again, a change of the course does', async ({
    page,
  }) => {
    await openCourse(page);
    await expect(page.locator('[data-thumb="ready"]')).toHaveCount(10);
    const v8 = await lecture(page, 8);
    await probe(page);
    await page.evaluate((course) => {
      const w = globalThis as unknown as {
        paigaresMock: { events: (topics: object[], on: (e: { type: string }) => void) => void };
        heard: string[];
      };
      w.heard = [];
      w.paigaresMock.events([{ topic: 'course', course }], (e) => w.heard.push(e.type));
    }, v8.course);
    const heard = () => page.evaluate(() => (globalThis as unknown as { heard: string[] }).heard);
    // The stroke changes the course at once; the mock's reader has read the page 1.5 s later.
    await writeElsewhere(page, v8.pages[0] ?? '', v8.pages[2] ?? '');
    await expect.poll(heard).toEqual(['course_changed', 'readings_changed']);
    expect(await count(page, 'course.get')).toBe(1);
  });
});

test.describe('Kurs: idle', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('row 12: once the previews are painted, nothing wakes up for 3 s', async ({ page }) => {
    await page.addInitScript(() => {
      const w = globalThis as unknown as Record<string, unknown> & { wakeUps: string[] };
      w.wakeUps = [];
      for (const name of [
        'setTimeout',
        'setInterval',
        'requestAnimationFrame',
        'requestIdleCallback',
      ]) {
        const original = w[name] as (...args: unknown[]) => unknown;
        w[name] = (...args: unknown[]) => {
          w.wakeUps.push(name);
          return original.apply(globalThis, args);
        };
      }
    });
    await openCourse(page);
    await expect(page.locator('[data-thumb="ready"]')).toHaveCount(10);
    await page.evaluate(() => ((globalThis as unknown as { wakeUps: string[] }).wakeUps = []));
    // Wait in Node, not in the page: the page's own timers are what is counted.
    await new Promise((resolve) => setTimeout(resolve, 3000));
    expect(
      await page.evaluate(() => (globalThis as unknown as { wakeUps: string[] }).wakeUps),
    ).toEqual([]);
  });
});

test.describe('Kurs: more than 50 lectures', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  for (const count of [50, 51]) {
    test(`AC12: ${count} lectures`, async ({ page }) => {
      await page.goto('/?mock=demo');
      await expect(page.getByRole('link', { name: new RegExp(`^${FIRST}`) })).toBeVisible();
      const course = await page.evaluate(async (n) => {
        const mock = (globalThis as unknown as { paigaresMock: Mock & { newId(): string } })
          .paigaresMock;
        const { session } = (await mock.call('session.open', {})) as { session: string };
        const created = (await mock.call('course.create', {
          session,
          id: mock.newId(),
          section: mock.newId(),
          title: 'Lange Reihe',
        })) as { course: string };
        for (let i = 2; i <= n; i++) {
          await mock.call('section.create', { session, id: mock.newId(), course: created.course });
        }
        return created.course;
      }, count);
      await page.goto(`/?mock=demo#/course/${course}`);
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Lange Reihe');
      const list = page.getByRole('list', { name: 'Vorlesungen' });
      // The newest row (one sheet: Vorlesung 1 has one page) and the tiles.
      await expect(list.locator('.grid-item')).toHaveCount(50);
      const range = page.getByText(/^Vorlesungen 1–50 von \d+$/);
      if (count > 50) await expect(range).toHaveText('Vorlesungen 1–50 von 51');
      else await expect(range).toHaveCount(0);
    });
  }
});

// Review findings ui-screens-1 to ui-screens-3 of 14 December 2026; each test failed before its
// fix.
test.describe('Kurs: undo across screens', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  const editorReady = (page: Page) =>
    expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');

  test('an undo that leads to another course shows that course', async ({ page }) => {
    await openCourse(page);
    const first = courseIdOf(page);
    // A step in the first course: its paper.
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Papier…' }).click();
    await page.getByRole('dialog').getByRole('radio', { name: 'Liniert' }).click();
    const pattern = async () =>
      (await core<{ paper: { pattern: string } }>(page, 'course.get', { course: first })).paper
        .pattern;
    await expect.poll(pattern).toBe('lined');
    await page.keyboard.press('Escape');
    await page.keyboard.press('Alt+ArrowLeft');
    await page.getByRole('link', { name: /^Programmieren/ }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Programmieren');
    const other = courseIdOf(page);
    const count = async (course: string) =>
      (await core<{ sections: unknown[] }>(page, 'course.get', { course })).sections.length;
    const others = await count(other);
    // Ctrl+Z takes back the paper of the first course and goes there.
    await page.keyboard.press('Control+z');
    await expect.poll(() => courseIdOf(page)).toBe(first);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(FIRST);
    await expect.poll(pattern).toBe('grid');
    // Mitschreiben writes into the course the screen names.
    await page.locator('[data-action="lecture.start"]').click();
    await editorReady(page);
    expect(page.url()).toContain(`/course/${first}/`);
    expect(await count(other)).toBe(others);
  });

  test('the toast of a trashed lecture brings that lecture back, also after Mitschreiben', async ({
    page,
  }) => {
    await openCourse(page);
    const course = courseIdOf(page);
    await sheet(page, 3).click();
    await editorReady(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Vorlesung in den Papierkorb' }).click();
    const toast = page.getByRole('status');
    await expect(toast).toContainText('Vorlesung 8 liegt im Papierkorb.');
    // A new lecture is a newer step of the journal than the trash.
    await page.locator('[data-action="lecture.start"]').click();
    await editorReady(page);
    await toast.getByRole('button', { name: 'Rückgängig' }).click();
    const numbers = async () =>
      (await core<{ sections: { number: number }[] }>(page, 'course.get', { course })).sections
        .map((s) => s.number)
        .sort((a, b) => a - b);
    await expect.poll(numbers).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9]);
  });

  test('the newest row is loaded again when another lecture becomes the newest', async ({
    page,
  }) => {
    await page.goto('/?mock=demo');
    await expect(page.getByRole('link', { name: new RegExp(`^${FIRST}`) })).toBeVisible();
    const library = await core<{ courses: { id: string; title: string }[] }>(
      page,
      'library.list',
      {},
    );
    const course = library.courses.find((c) => c.title === FIRST)?.id ?? '';
    const got = await core<{ sections: { id: string; number: number }[] }>(page, 'course.get', {
      course,
    });
    const v8 = got.sections.find((s) => s.number === 8)?.id ?? '';
    // Straight into the editor: no page list of Vorlesung 8 is known to the Kurs screen.
    await page.goto(`/?mock=demo#/course/${course}/lecture/${v8}`);
    await editorReady(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Vorlesung in den Papierkorb' }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(FIRST);
    await expect(page.locator('.newest .sheet[data-thumb="ready"]').first()).toBeVisible();
    await page.getByRole('status').getByRole('button', { name: 'Rückgängig' }).click();
    await expect(page.locator('.newest .caption .title')).toHaveText('Vorlesung 8');
    await expect(page.locator('.newest .sheet[data-thumb="ready"]')).toHaveCount(3);
    const hrefs = await page
      .locator('.newest a.grid-item')
      .evaluateAll((els) => els.map((el) => el.getAttribute('href') ?? ''));
    expect(hrefs).toHaveLength(3);
    for (const href of hrefs) expect(href).toContain(`/lecture/${v8}/page/`);
  });
});
