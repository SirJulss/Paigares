// The Test 1 core flows against the MockBackend (plan, "Qualität", cap "Schritte": core flows by
// Playwright with pen events and with touch only): create a course, write a synthetic stroke,
// undo, redo, move the lecture to the trash and restore it. Once with pen events, once with the
// keyboard alone, once with touch alone. What the UI stored is read back through the same
// contract from the page's MockBackend (`globalThis.paigaresMock`, set by src/lib/connect.ts).

import { expect, test, type CDPSession, type Page } from '@playwright/test';
import { core } from './editor-probe';

const COURSE = 'Theoretische Informatik';

/** Strokes on a page, read from the core's ink batch (u32 count at byte 32). */
async function strokes(page: Page, pageId: string): Promise<number> {
  return page.evaluate(async (id) => {
    const mock = (
      globalThis as unknown as {
        paigaresMock: { call: (n: string, a: object) => Promise<Uint8Array> };
      }
    ).paigaresMock;
    const bytes = await mock.call('ink.page', { page: id });
    return new DataView(bytes.buffer, bytes.byteOffset).getUint32(32, true);
  }, pageId);
}

function pageIdOf(page: Page): string {
  const match = /\/page\/([0-9A-Z]{26})/.exec(new URL(page.url()).hash);
  if (!match?.[1]) throw new Error(`no page in ${page.url()}`);
  return match[1];
}

async function editorReady(page: Page) {
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

/** A point on the page, as fractions of the page area's width. */
async function at(page: Page, fx: number, fy: number) {
  const box = await page.locator('.stage').boundingBox();
  if (!box) throw new Error('no stage');
  return { x: box.x + fx * box.width, y: box.y + fy * box.width };
}

/** A stroke with pen events (Chromium: CDP mouse events with pointerType pen), else the mouse. */
async function penStroke(page: Page, cdp: CDPSession | undefined) {
  const [first, ...rest] = [
    await at(page, 0.2, 0.3),
    await at(page, 0.3, 0.32),
    await at(page, 0.4, 0.29),
    await at(page, 0.5, 0.31),
  ];
  if (!first) return;
  if (!cdp) {
    await page.mouse.move(first.x, first.y);
    await page.mouse.down();
    for (const p of rest) await page.mouse.move(p.x, p.y, { steps: 4 });
    await page.mouse.up();
    return;
  }
  const send = (
    type: 'mousePressed' | 'mouseMoved' | 'mouseReleased',
    p: { x: number; y: number },
    extra: object = {},
  ) =>
    cdp.send('Input.dispatchMouseEvent', {
      type,
      x: p.x,
      y: p.y,
      pointerType: 'pen',
      button: 'left',
      buttons: type === 'mouseReleased' ? 0 : 1,
      clickCount: 1,
      force: 0.5,
      ...extra,
    });
  await send('mousePressed', first);
  for (const p of rest) await send('mouseMoved', p);
  await send('mouseReleased', rest.at(-1) ?? first);
}

/** A finger stroke and multi-finger taps through CDP touch events (Chromium). */
async function touch(
  cdp: CDPSession,
  type: 'touchStart' | 'touchMove' | 'touchEnd',
  points: { x: number; y: number }[],
) {
  await cdp.send('Input.dispatchTouchEvent', {
    type,
    touchPoints: points.map((p, id) => ({ x: p.x, y: p.y, id, radiusX: 4, radiusY: 4 })),
  });
}

async function fingerStroke(page: Page, cdp: CDPSession) {
  const a = await at(page, 0.2, 0.3);
  await touch(cdp, 'touchStart', [a]);
  for (let i = 1; i <= 8; i++)
    await touch(cdp, 'touchMove', [{ x: a.x + i * 15, y: a.y + (i % 2) * 6 }]);
  await touch(cdp, 'touchEnd', []);
}

async function fingerTap(page: Page, cdp: CDPSession, fingers: number) {
  const base = await at(page, 0.5, 0.6);
  const points = Array.from({ length: fingers }, (_, i) => ({ x: base.x + i * 60, y: base.y }));
  await touch(cdp, 'touchStart', points);
  await touch(cdp, 'touchEnd', []);
}

/** Watches for console errors; every flow ends without one. */
function watchErrors(page: Page) {
  const errors: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(e.message));
  return errors;
}

test.describe('with pen events', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('create a course, write, undo, redo, trash and restore the lecture', async ({
    page,
    browserName,
  }) => {
    const errors = watchErrors(page);
    const cdp = browserName === 'chromium' ? await page.context().newCDPSession(page) : undefined;
    await page.goto('/');

    // Kurs anlegen → Name → anlegen: Vorlesung 1 opens (2 steps + typing).
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await page.getByLabel('Name des Kurses').fill(COURSE);
    await page.getByLabel('Name des Kurses').press('Enter');
    await editorReady(page);
    const pageId = pageIdOf(page);

    await penStroke(page, cdp);
    await expect.poll(() => strokes(page, pageId)).toBe(1);

    // Undo, then Redo appears in its reserved slot without moving the other controls.
    const more = page.locator('[data-action="more.open"]');
    const before = await more.boundingBox();
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(() => strokes(page, pageId)).toBe(0);
    await expect(page.locator('[data-action="edit.redo"]')).toBeVisible();
    expect(await more.boundingBox()).toEqual(before);
    await page.locator('[data-action="edit.redo"]').click();
    await expect.poll(() => strokes(page, pageId)).toBe(1);

    // Vorlesung in den Papierkorb: the course opens with a toast; no dialog.
    await more.click();
    await page.getByRole('menuitem', { name: 'Vorlesung in den Papierkorb' }).click();
    await expect(page.getByRole('status')).toContainText('Vorlesung 1 liegt im Papierkorb.');
    await expect(page.getByText('Noch keine Vorlesung')).toBeVisible();

    // Papierkorb → Wiederherstellen.
    await page.locator('[data-action="nav.back"]').click();
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Papierkorb' }).click();
    await page.getByRole('button', { name: '„Vorlesung 1“ wiederherstellen' }).click();
    await expect(page.getByText('Der Papierkorb ist leer')).toBeVisible();

    // The lecture is back with its ink.
    await page.locator('[data-action="nav.back"]').click();
    await page.getByRole('link', { name: new RegExp(COURSE) }).click();
    await expect(page.getByRole('link', { name: /Vorlesung 1/ })).toBeVisible();
    expect(await strokes(page, pageId)).toBe(1);
    expect(errors).toEqual([]);
  });
});

test.describe('with the keyboard alone', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('create a course, trash it, undo, redo, restore', async ({ page }) => {
    const errors = watchErrors(page);
    await page.goto('/');
    // Tab only once the first start is on screen; earlier presses land on the empty body.
    await expect(page.getByRole('button', { name: 'Kurs anlegen' })).toBeVisible();

    // ⋮, then Kurs anlegen; Enter opens the field, Enter creates.
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await expect(page.getByRole('button', { name: 'Kurs anlegen' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByLabel('Name des Kurses')).toBeFocused();
    await page.keyboard.type(COURSE);
    await page.keyboard.press('Enter');
    await editorReady(page);

    // Single keys switch tools; Alt+← goes up to the course.
    await page.keyboard.press('2');
    await expect(page.locator('[data-action="pen.marker"]')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await page.keyboard.press('e');
    await expect(page.locator('[data-action="tool.eraser"]')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await page.keyboard.press('Alt+ArrowLeft');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(COURSE);

    // ⋮ → Kurs in den Papierkorb, with arrow keys in the menu.
    await page.locator('[data-action="more.open"]').focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('menuitem').first()).toBeFocused();
    await page.keyboard.press('End');
    await expect(page.getByRole('menuitem', { name: 'Kurs in den Papierkorb' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('status')).toContainText(`„${COURSE}“ liegt im Papierkorb.`);
    await expect(page.getByText('Noch keine Kurse')).toBeVisible();

    // Ctrl+Z brings it back, Ctrl+Shift+Z trashes it again.
    await page.keyboard.press('Control+z');
    await expect(page.getByRole('link', { name: new RegExp(COURSE) })).toBeVisible();
    await page.keyboard.press('Control+Shift+z');
    await expect(page.getByText('Noch keine Kurse')).toBeVisible();

    // ⋮ → Papierkorb → Wiederherstellen, by keyboard.
    await page.locator('[data-action="more.open"]').focus();
    await page.keyboard.press('Enter');
    await page.getByRole('menuitem', { name: 'Papierkorb' }).focus();
    await page.keyboard.press('Enter');
    const restore = page.getByRole('button', { name: `„${COURSE}“ wiederherstellen` });
    for (
      let i = 0;
      i < 6 && !(await restore.evaluate((el) => el === document.activeElement));
      i++
    ) {
      await page.keyboard.press('Tab');
    }
    await expect(restore).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByText('Der Papierkorb ist leer')).toBeVisible();
    await page.keyboard.press('Alt+ArrowLeft');
    await expect(page.getByRole('link', { name: new RegExp(COURSE) })).toBeVisible();
    expect(errors).toEqual([]);
  });
});

test.describe('with touch alone', () => {
  test.use({
    locale: 'de-DE',
    viewport: { width: 800, height: 1280 },
    hasTouch: true,
  });

  test('create, write with a finger, two- and three-finger taps, trash, restore', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'touch strokes need CDP touch events');
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await page.goto('/');

    await page.getByRole('button', { name: 'Kurs anlegen' }).tap();
    await page.getByLabel('Name des Kurses').tap();
    await page.keyboard.type(COURSE);
    await page.getByRole('button', { name: 'Kurs anlegen' }).tap();
    await editorReady(page);
    const pageId = pageIdOf(page);

    // Before any pen, one finger writes (plan, "Ohne Stift schreibt ein Finger").
    await fingerStroke(page, cdp);
    await expect.poll(() => strokes(page, pageId)).toBe(1);
    await page.waitForTimeout(300);

    // Off until the person switches the gesture on (UX-2FTAP).
    await fingerTap(page, cdp, 2);
    await page.waitForTimeout(300);
    expect(await strokes(page, pageId)).toBe(1);
    // Then two fingers undo, three redo.
    await core(page, 'prefs.set', { gestures: { two_finger_undo: true, barrel_erase: true } });
    await fingerTap(page, cdp, 2);
    await expect.poll(() => strokes(page, pageId)).toBe(0);
    await fingerTap(page, cdp, 3);
    await expect.poll(() => strokes(page, pageId)).toBe(1);

    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menuitem', { name: 'Vorlesung in den Papierkorb' }).tap();
    await expect(page.getByText('Noch keine Vorlesung')).toBeVisible();
    await page.locator('[data-action="nav.back"]').tap();
    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menuitem', { name: 'Papierkorb' }).tap();
    await page.getByRole('button', { name: '„Vorlesung 1“ wiederherstellen' }).tap();
    await expect(page.getByText('Der Papierkorb ist leer')).toBeVisible();
    expect(await strokes(page, pageId)).toBe(1);

    // Every control is a 48 px target on touch.
    await page.locator('[data-action="nav.back"]').tap();
    for (const control of await page.locator('button, a[href]').all()) {
      const box = await control.boundingBox();
      if (box) expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(48);
    }
    expect(errors).toEqual([]);
  });
});
