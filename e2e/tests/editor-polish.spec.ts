// Fresh beauty round of 13 December 2026, loop 0 of the editor: on expanded the course name in
// ‹ pushed the pens (M targets) to a different x in every course. The way back now has a fixed
// width and truncates the name, so Stift 1 starts at the same x whatever the course is called.

import { expect, test, type Browser } from '@playwright/test';
import { editorReady } from './editor-probe';

test.use({ locale: 'de-DE' });

/** Opens a fresh course called `name` at 1280x800 and returns where Stift 1 starts. */
async function penStart(browser: Browser, baseURL: string, name: string): Promise<number> {
  const page = await browser.newPage({
    baseURL,
    locale: 'de-DE',
    viewport: { width: 1280, height: 800 },
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill(name);
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
  await expect(page.locator('.back-named')).toBeVisible();
  const box = await page.locator('[data-action="pen.1"]').boundingBox();
  await page.close();
  if (!box) throw new Error('no Stift 1');
  return box.x;
}

test('Stift 1 starts at the same x in a short and a long course name at 1280x800', async ({
  browser,
  baseURL,
}) => {
  const base = baseURL ?? '';
  const short = await penStart(browser, base, 'ThI');
  const long = await penStart(browser, base, 'Theoretische Informatik und Logik für Lehramt');
  expect(Math.abs(short - long)).toBeLessThanOrEqual(0.5);
});
