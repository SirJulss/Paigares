// The Kurs screen (docs/screens/course.md): undo after the trash and inside the paper popover
// (AC4, AC5), the page previews of variant B (AC1, AC2, AC8, AC10), the keyboard grid (AC6) and
// the accessible names (AC13). Demo data: packages/api/src/demo.ts.

import { expect, test, type Page } from '@playwright/test';

const FIRST = 'Theoretische Informatik';

async function openCourse(page: Page, name = FIRST, query = '?mock=demo') {
  await page.goto(`/${query}`);
  await page.getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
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
    const meta = page.locator('p.meta');
    await expect(meta).toContainText('Kariert 5 mm');
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Papier…' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('radio', { name: 'Liniert' }).click();
    await expect(meta).toContainText('Liniert');
    // The focus is still inside the popover.
    await expect(dialog.getByRole('radio', { name: 'Liniert' })).toBeFocused();
    await page.keyboard.press('Control+z');
    await expect(meta).toContainText('Kariert 5 mm');
    await page.keyboard.press('Control+Shift+z');
    await expect(meta).toContainText('Liniert');
  });
});
