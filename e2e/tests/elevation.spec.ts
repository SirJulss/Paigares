// Elevation of raised surfaces (ux-design-system §8.10): light themes draw the shadow, dark
// themes the 1 px top highlight. Light themes set --edge-highlight to none and dark themes set
// --shadow-N to none, and none cannot stand in a shadow list, so `box-shadow: var(--shadow-N),
// var(--edge-highlight)` was invalid in every theme and the browser dropped it: the confirmation
// dialog, the pairing sheet, the page overview and the page indicator showed neither. Each test
// failed on that code. The shadow now stays on the surface and the highlight has its own layer.

import { expect, test, type Page } from '@playwright/test';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

async function openLecture(page: Page, scenario = 'demo') {
  await page.goto(`/?mock=${scenario}`);
  await page.locator('.screen-row').first().click();
  await page
    .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
    .first()
    .click();
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

/** A raised surface: how to open it, the surface, and the element whose ::after (or itself,
 * without a pseudo) carries the highlight. */
interface Surface {
  name: string;
  open: (page: Page) => Promise<void>;
  surface: string;
  highlight: string;
  pseudo: '::after' | null;
}

const surfaces: Surface[] = [
  {
    name: 'the confirmation dialog (Papierkorb leeren)',
    open: async (page) => {
      await page.goto('/?mock=demo#/trash');
      await page.locator('header [data-action="more.open"]').click();
      await page.getByRole('menu').locator('[data-action="trash.empty"]').click();
    },
    surface: 'dialog[open]',
    highlight: 'dialog[open]',
    pseudo: '::after',
  },
  {
    name: 'the pairing sheet (Weiteres Gerät koppeln)',
    open: async (page) => {
      await page.goto('/?mock=demo&server=ok#/settings');
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] .code').waitFor();
    },
    surface: 'dialog[open]',
    highlight: 'dialog[open]',
    pseudo: '::after',
  },
  {
    // The sheet scrolls its pages under a sticky head, so the head carries the highlight: it
    // stays at the sheet's top edge while the pages scroll.
    name: 'the page overview',
    open: async (page) => {
      await openLecture(page);
      await page.keyboard.press('g');
      await page.locator('dialog[open] .page').first().waitFor();
    },
    surface: 'dialog[open]',
    highlight: 'dialog[open] .head',
    pseudo: null,
  },
  {
    // The indicator hides within a second of the last scroll, so it is read when it appears.
    name: 'the page indicator',
    open: async (page) => {
      await openLecture(page);
      await page.locator('.stage').hover();
      await page.mouse.wheel(0, 300);
    },
    surface: '.indicator',
    highlight: '.indicator',
    pseudo: '::after',
  },
  {
    name: 'the export slide-over',
    open: async (page) => {
      await openLecture(page);
      await page.keyboard.press('Control+Shift+E');
      await page.locator('dialog[open] [data-thumb]').first().waitFor();
    },
    surface: 'dialog[open]',
    highlight: 'dialog[open]',
    pseudo: '::after',
  },
  {
    // The error card stays, the progress card goes with its job; both are the same surface.
    name: 'the export card',
    open: async (page) => {
      await openLecture(page, 'export-writefail');
      await page.keyboard.press('Control+Shift+E');
      await page.locator('dialog[open] [data-thumb]').first().waitFor();
      await page.locator('dialog[open] [data-action="export.run"]').click();
      await page.locator('.card').waitFor();
    },
    surface: '.card',
    highlight: '.card',
    pseudo: '::after',
  },
  {
    name: 'the PDF import card',
    open: async (page) => {
      await openLecture(page);
      await page.evaluate(() => {
        const mock = (
          globalThis as unknown as {
            paigaresMock: { dropPdf(name: string, bytes: Uint8Array): string };
          }
        ).paigaresMock;
        mock.dropPdf('Notizen.txt', new TextEncoder().encode('no PDF'));
      });
      await page.locator('.card').waitFor();
    },
    surface: '.card',
    highlight: '.card',
    pseudo: '::after',
  },
];

/** The computed box-shadow of `selector` (with `pseudo`), read the moment it is in the page. */
async function shadowOf(page: Page, selector: string, pseudo: string | null): Promise<string> {
  const handle = await page.waitForFunction(
    ([selector, pseudo]) => {
      const el = document.querySelector(selector);
      return el ? getComputedStyle(el, pseudo).boxShadow : undefined;
    },
    [selector, pseudo] as const,
  );
  return (await handle.jsonValue()) as string;
}

for (const s of surfaces) {
  test.describe(s.name, () => {
    test('casts its shadow in the light theme', async ({ page }) => {
      await page.emulateMedia({ colorScheme: 'light' });
      await s.open(page);
      const shadow = await shadowOf(page, s.surface, null);
      await expect(page.locator('html')).toHaveAttribute('data-theme', 'paigares-light');
      expect(shadow).not.toBe('none');
    });

    test('shows its top highlight in the dark theme', async ({ page }) => {
      await page.emulateMedia({ colorScheme: 'dark' });
      await s.open(page);
      const highlight = await shadowOf(page, s.highlight, s.pseudo);
      await expect(page.locator('html')).toHaveAttribute('data-theme', 'paigares-dark');
      expect(highlight).toMatch(/inset/);
    });
  });
}
