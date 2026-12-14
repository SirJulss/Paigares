// Smoke test: the Bibliothek at the first start, in the system's language and theme.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

const languages = [
  {
    locale: 'de-DE',
    lang: 'de',
    title: 'Kurse',
    empty: 'Noch keine Kurse',
    body: 'Lege für jede Vorlesungsreihe einen Kurs an. Deine Notizen werden auf diesem Gerät gespeichert.',
    create: 'Kurs anlegen',
  },
  {
    locale: 'en-GB',
    lang: 'en',
    title: 'Courses',
    empty: 'No courses yet',
    body: 'Create a course for each lecture series. Your notes are saved on this device.',
    create: 'Create course',
  },
] as const;

/** Collects console errors and uncaught exceptions; the beauty round allows none. */
function watchErrors(page: Page) {
  const errors: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  page.on('pageerror', (error) => errors.push(error.message));
  return errors;
}

for (const l of languages) {
  test.describe(`system language ${l.locale}`, () => {
    test.use({ locale: l.locale });

    test('shows the first-start empty state inside the list frame', async ({ page }) => {
      const errors = watchErrors(page);
      await page.goto('/');

      await expect(page.locator('html')).toHaveAttribute('lang', l.lang);
      await expect(page.getByRole('heading', { level: 1 })).toHaveText(l.title);

      const frame = page.getByRole('region', { name: l.empty });
      await expect(frame.getByRole('heading', { level: 2 })).toHaveText(l.empty);
      await expect(frame.getByText(l.body)).toBeVisible();

      // Test 1 offers only what works: no home server, no 0.3 import, no example yet.
      const buttons = frame.getByRole('button');
      await expect(buttons).toHaveText([l.create]);
      await expect(frame.getByRole('button', { name: l.create })).toHaveAttribute(
        'data-action',
        'course.create',
      );

      // Keyboard alone: the header's ⋮ comes first, then the primary action.
      await page.keyboard.press('Tab');
      await page.keyboard.press('Tab');
      await expect(frame.getByRole('button', { name: l.create })).toBeFocused();

      expect(errors).toEqual([]);
    });
  });
}

test.describe('language choice', () => {
  test.use({ locale: 'de-DE' });

  test('follows the system without storing it as a choice', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'de');
    expect(await page.evaluate(() => localStorage.getItem('paigares.locale'))).toBeNull();
  });

  test('an explicit choice wins over the system language', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('paigares.locale', 'en'));
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Courses');
  });
});

test.describe('theme', () => {
  for (const [scheme, theme] of [
    ['light', 'paigares-light'],
    ['dark', 'paigares-dark'],
  ] as const) {
    test(`follows the system: ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.goto('/');
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    });
  }

  test('switches live when the system switches', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'light' });
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'paigares-light');
    await page.emulateMedia({ colorScheme: 'dark' });
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'paigares-dark');
  });
});

test.describe('accessibility', () => {
  for (const scheme of ['light', 'dark'] as const) {
    test(`axe finds nothing serious or critical (${scheme})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.goto('/');
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
      const { violations } = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      const serious = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
      expect(serious.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    });
  }
});

test.describe('phone, 360 × 800 with touch', () => {
  test.use({ viewport: { width: 360, height: 800 }, hasTouch: true, locale: 'de-DE' });

  test('fits the width and keeps 48 px targets', async ({ page }) => {
    await page.goto('/');
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBe(0);
    for (const button of await page.getByRole('button').all()) {
      const box = await button.boundingBox();
      expect(box?.height ?? 0).toBeGreaterThanOrEqual(48);
    }
  });

  test('puts the actions in the bottom 40 %, in reach of the thumb', async ({ page }) => {
    await page.goto('/');
    const create = await page.getByRole('button', { name: 'Kurs anlegen' }).boundingBox();
    expect(create?.y ?? 0).toBeGreaterThanOrEqual(800 * 0.6);
  });
});

test.describe('while the core is slow', () => {
  test.use({ locale: 'de-DE' });

  test('the title and ⋮ appear at once, the skeleton follows, then the courses', async ({
    page,
  }) => {
    // Every call waits 1.5 s: the shell no longer waits for the session and the preferences.
    await page.goto('/?mock=demo&latency=1500');
    await expect(page.getByRole('heading', { level: 1, name: 'Kurse' })).toBeVisible({
      timeout: 1000,
    });
    await expect(page.locator('[data-action="more.open"]')).toBeVisible({ timeout: 1000 });
    await expect(
      page.locator('.screen-frame[aria-busy="true"] .screen-skeleton').first(),
    ).toBeVisible({ timeout: 1000 });
    await expect(page.locator('.screen-row').first()).toBeVisible({ timeout: 10_000 });
  });
});
