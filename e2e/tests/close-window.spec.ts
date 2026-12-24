// Closing the window while a stroke is not saved (#19). The stroke's save failed and is tried
// again, so it lives only in the page. In the app the shell asks the page before it closes the
// window (`paigares:close`, crates/app/src/closing.rs); the tests ask the same way, and what the
// page then does to its window is noted instead of done. In a browser the page has `beforeunload`.
// packages/ui/src/lib/closing.svelte.test.ts has the cases of the waiting itself.

import { AxeBuilder } from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { newCourse, probe, saved, setFaults } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

/** One stroke by mouse, `row` px below the top of the page's area. */
async function write(page: Page, row: number): Promise<void> {
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  const [x, y] = [stage.x + stage.width * 0.35, stage.y + row];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y + 6, { steps: 4 });
  await page.mouse.move(x + 120, y, { steps: 4 });
  await page.mouse.up();
}

/** A lecture with one stroke saved and one whose save fails since. */
async function withWaitingStroke(page: Page): Promise<void> {
  await newCourse(page);
  await write(page, 250);
  await expect.poll(() => saved(page)).toEqual([1]);
  await probe(page, { adds: 'retry' });
  await write(page, 350);
  await expect(page.locator('.toast')).toContainText('noch nicht gespeichert');
}

/** The window's X in the app; true when the page lets the window go at once. */
const pressClose = (page: Page) =>
  page.evaluate(() => dispatchEvent(new Event('paigares:close', { cancelable: true })));

/** How often the page has closed its window. */
async function noteCloses(page: Page): Promise<() => Promise<number>> {
  await page.evaluate(() => {
    Object.assign(globalThis, { closes: 0 });
    window.close = () => void (globalThis as unknown as { closes: number }).closes++;
  });
  return () => page.evaluate(() => (globalThis as unknown as { closes: number }).closes);
}

test('the window waits for a stroke that is not saved and closes once it is', async ({ page }) => {
  await withWaitingStroke(page);
  const closes = await noteCloses(page);

  expect(await pressClose(page)).toBe(false);
  await page.waitForTimeout(700);
  expect(await closes()).toBe(0);
  await setFaults(page, {});
  await expect.poll(closes, { timeout: 2_000 }).toBe(1);
  expect(await saved(page)).toEqual([2]);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);

  // Nothing waits any more: the next X closes at once.
  expect(await pressClose(page)).toBe(true);
});

test('a stroke that cannot be saved is given up only by a press on Trotzdem schließen', async ({
  page,
}) => {
  await withWaitingStroke(page);
  const closes = await noteCloses(page);
  const dialog = page.getByRole('alertdialog', {
    name: 'Deine letzte Änderung ist nicht gespeichert',
  });
  const stay = dialog.getByRole('button', { name: 'Weiterschreiben' });

  expect(await pressClose(page)).toBe(false);
  await expect(dialog).toBeVisible();
  await expect(stay).toBeFocused();
  // Beauty round of 24 December 2026: the way that loses nothing is the filled button, and what
  // the toast says about the same ink is not said twice.
  await expect(stay).toHaveClass(/primary/);
  await expect(dialog).toContainText('Schreibst du weiter, bleibt das Fenster offen.');
  await expect(page.locator('.toast')).toHaveCount(0);
  const axe = await new AxeBuilder({ page }).include('dialog').analyze();
  expect(axe.violations).toEqual([]);

  // Escape and the first button keep the window, and the person writes on.
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('.toast')).toContainText('noch nicht gespeichert');
  await write(page, 450);
  expect(await pressClose(page)).toBe(false);
  const two = page.getByRole('alertdialog', {
    name: 'Deine letzten 2 Änderungen sind nicht gespeichert',
  });
  await two.getByRole('button', { name: 'Weiterschreiben' }).click();
  await expect(two).toHaveCount(0);
  expect(await closes()).toBe(0);

  expect(await pressClose(page)).toBe(false);
  await two.getByRole('button', { name: 'Trotzdem schließen' }).click();
  await expect.poll(closes).toBe(1);
  expect(await saved(page)).toEqual([1]);
});

test('in a browser the page asks before it is left, only while a stroke waits', async ({
  page,
}) => {
  await withWaitingStroke(page);
  const asked: string[] = [];
  page.on('dialog', (dialog) => {
    asked.push(dialog.type());
    void dialog.dismiss();
  });
  await page.close({ runBeforeUnload: true });
  await expect.poll(() => asked).toEqual(['beforeunload']);
  expect(page.isClosed()).toBe(false);

  // Saved after all: the page goes without a question.
  await setFaults(page, {});
  await expect.poll(() => saved(page)).toEqual([2]);
  const gone = page.waitForEvent('close');
  await page.close({ runBeforeUnload: true });
  await gone;
  expect(asked).toHaveLength(1);
});
