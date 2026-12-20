// Koppeln (docs/screens/pair.md): the section Heimserver of Einstellungen, the form Mit
// Heimserver verbinden and the surface Gerät koppeln, against the MockBackend's home server
// (`&server=`). Acceptance criteria 1 to 6 and 8 to 11; criterion 7 (which addresses connect)
// is the core's, tested in crates/sync and crates/server.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

function watchErrors(page: Page) {
  const errors: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  page.on('pageerror', (error) => errors.push(error.message));
  return errors;
}

async function serious(page: Page) {
  const results = await new AxeBuilder({ page }).analyze();
  return results.violations
    .filter((v) => v.impact === 'serious' || v.impact === 'critical')
    .map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`);
}

const address = (page: Page) => page.getByLabel('Adresse');
const code = (page: Page) => page.getByLabel('Code');

test.describe('Mit Heimserver verbinden', () => {
  test.use({ locale: 'de-DE' });

  test('pairs from the library in four steps plus typing, by keyboard alone', async ({ page }) => {
    const errors = watchErrors(page);
    await page.goto('/?mock=demo');
    // ⋮, Einstellungen, Mit Heimserver verbinden…, Verbinden mit …
    await page.locator('[data-action="more.open"]').click();
    await page.locator('[role="menu"] [data-action="app.settings"]').click();
    const entry = page.locator('[data-action="server.connect"]');
    await expect(
      page.getByText('Nicht verbunden. Deine Notizen sind auf diesem Gerät.'),
    ).toBeVisible();
    await entry.click();
    await expect(page).toHaveURL(/#\/pair$/);
    await expect(
      page.getByRole('heading', { level: 1, name: 'Mit Heimserver verbinden' }),
    ).toBeVisible();

    // The address field has the focus; the button says what it will do.
    await expect(address(page)).toBeFocused();
    await expect(page.locator('[data-action="pair.check"]')).toHaveText('Heimserver prüfen');
    await page.keyboard.type('127.0.0.1:8795');
    // Leaving the field asks the home server who it is: the card, and the button's new label.
    await page.keyboard.press('Tab');
    const card = page.locator('.card');
    await expect(card).toContainText('Heimserver „Zuhause“');
    await expect(card).toContainText('127.0.0.1:8795');
    await expect(card).toContainText('7 Kurse werden hochgeladen');
    await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
    await expect(code(page)).toBeFocused();
    await page.keyboard.type('k7qm-4xpa');
    // Typing the code keeps the card; Enter runs the one button.
    await expect(card).toBeVisible();
    const connect = page.locator('[data-action="pair.connect"]');
    await expect(connect).toHaveText('Verbinden mit Zuhause (127.0.0.1:8795)');
    await page.keyboard.press('Enter');

    const title = page.getByRole('heading', { level: 1, name: 'Verbunden mit Zuhause' });
    await expect(title).toBeFocused();
    await expect(page.getByText('7 Kurse werden hochgeladen.')).toBeVisible();
    await expect(page.locator('main [role="status"]')).toHaveText('Verbunden mit Zuhause');
    await page.locator('[data-action="pair.done"]').click();
    await expect(page).toHaveURL(/#\/$/);
    expect(errors).toEqual([]);
  });

  test('a pasted pairing link fills address and code and connects nothing', async ({ page }) => {
    await page.goto('/?mock=demo#/pair');
    await address(page).focus();
    // A paste event with the link as its text (built by hand: not every engine lets a script
    // construct a ClipboardEvent with data).
    await page.evaluate(() => {
      const link = 'paigares://pair?s=http%3A%2F%2F127.0.0.1%3A8795&c=R2DW-9HTC';
      const event = new Event('paste', { bubbles: true, cancelable: true });
      Object.defineProperty(event, 'clipboardData', { value: { getData: () => link } });
      document.activeElement?.dispatchEvent(event);
    });
    await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
    await expect(code(page)).toHaveValue('R2DW-9HTC');
    await expect(page.locator('.card')).toContainText('Heimserver „Zuhause“');
    // Nothing connected: the device is still not paired.
    const state = await page.evaluate(() =>
      (
        globalThis as unknown as {
          paigaresMock: { call(name: string, args: object): Promise<{ state: string }> };
        }
      ).paigaresMock.call('server.status', {}),
    );
    expect(state.state).toBe('none');
    await expect(page.locator('[data-action="pair.connect"]')).toBeVisible();
  });

  test('mistakes show under their field before any request, and go with the next key', async ({
    page,
  }) => {
    await page.goto('/?mock=demo#/pair');
    await page.locator('[data-action="pair.check"]').click();
    await expect(address(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('.help.error')).toHaveText('Gib die Adresse deines Heimservers ein.');
    await address(page).fill('http://192.168.1.5:8795');
    await expect(page.locator('.help.error')).toHaveCount(0);
    await page.locator('[data-action="pair.check"]').click();
    await expect(page.locator('.help.error')).toHaveText(
      'Paigares verbindet nur über https://, außer mit diesem Gerät.',
    );
    // The error is tied to its field.
    const described = await address(page).getAttribute('aria-describedby');
    await expect(page.locator(`[id="${described}"]`)).toContainText('https://');

    await address(page).fill('http://127.0.0.1:8795');
    await page.locator('[data-action="pair.check"]').click();
    await code(page).fill('K7QM-4XP0');
    await page.locator('[data-action="pair.connect"]').click();
    await expect(code(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('.help.error')).toHaveText(
      'Der Code hat 8 oder 16 Zeichen aus Buchstaben und Ziffern.',
    );
    // Editing the address takes the card away again: it belonged to the old address.
    await address(page).fill('http://127.0.0.1:9000');
    await expect(page.locator('.card')).toHaveCount(0);
    await expect(page.locator('[data-action="pair.check"]')).toBeVisible();
  });

  for (const [server, message] of [
    ['codewrong', 'Der Code stimmt nicht. Prüfe ihn auf dem anderen Gerät. Noch 3 Versuche.'],
    ['codeexpired', 'Der Code ist abgelaufen. Zeige auf dem anderen Gerät einen neuen Code.'],
    ['codeused', 'Der Code wurde schon benutzt. Zeige auf dem anderen Gerät einen neuen Code.'],
    [
      'ratelimit',
      'Gerade kommen zu viele falsche Codes an. Zeige auf dem anderen Gerät einen neuen Code.',
    ],
  ] as const) {
    test(`a refused code (${server}) says why under the code and keeps the address`, async ({
      page,
    }) => {
      await page.goto(`/?mock=demo&server=${server}#/pair`);
      await address(page).fill('http://127.0.0.1:8795');
      await page.locator('[data-action="pair.check"]').click();
      await code(page).fill('K7QM-4XPA');
      await page.locator('[data-action="pair.connect"]').click();
      await expect(page.locator('.help.error')).toHaveText(message);
      await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
      await expect(code(page)).toBeFocused();
      // The code is selected for retyping.
      const selected = await code(page).evaluate(
        (el: HTMLInputElement) => el.selectionEnd === el.value.length && el.selectionStart === 0,
      );
      expect(selected).toBe(true);
      // The 16-character code of a flooded home server fits the same field.
      await code(page).fill('K7QM-4XPA-K7QM-4XPA');
      await expect(page.locator('.help.error')).toHaveCount(0);
    });
  }

  test('an unreachable home server keeps the form and offers to try again', async ({ page }) => {
    await page.goto('/?mock=demo&server=unreachable#/pair');
    await address(page).fill('http://127.0.0.1:8795');
    // Leaving the address field asks the home server, which does not answer.
    await code(page).fill('K7QM-4XPA');
    const block = page.locator('.block');
    await expect(block).toContainText('Der Heimserver ist nicht erreichbar');
    await expect(block).toContainText('Deine Notizen sind auf diesem Gerät sicher.');
    await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
    await expect(code(page)).toHaveValue('K7QM-4XPA');
    // One button on the page: it now tries again.
    await expect(page.locator('main button[type="submit"]')).toHaveCount(0);
    await page.locator('[data-action="pair.retry"]').click();
    await expect(block).toContainText('Der Heimserver ist nicht erreichbar');
  });

  test('a slow check says so after a moment and ‹ leads back to Einstellungen', async ({
    page,
  }) => {
    await page.goto('/?mock=demo&latency=1200#/pair');
    await address(page).fill('http://127.0.0.1:8795');
    await page.locator('[data-action="pair.check"]').click();
    await expect(page.locator('main [role="status"]')).toHaveText('Paigares prüft den Heimserver.');
    await expect(address(page)).toBeEditable();
    await page.locator('[data-action="nav.back"]').click();
    await expect(page).toHaveURL(/#\/settings$/);
    // And from there back to where Einstellungen was opened, not into the form again.
    await page.locator('[data-action="nav.back"]').click();
    await expect(page).toHaveURL(/#\/$/);
  });
});

test.describe('Gerät koppeln and the device list', () => {
  test.use({ locale: 'de-DE' });

  test('shows the code, its address and how long it is valid, and returns focus', async ({
    page,
    context,
    browserName,
  }) => {
    if (browserName === 'chromium') {
      await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    }
    await page.goto('/?mock=demo&server=ok#/settings');
    await expect(
      page.getByText(/^Verbunden mit Zuhause, zuletzt synchronisiert \d\d:\d\d$/),
    ).toBeVisible();
    const row = page.locator('[data-action="device.pair"]');
    await row.click();
    const sheet = page.locator('dialog[open]');
    await expect(sheet.getByRole('heading', { name: 'Gerät koppeln' })).toBeVisible();
    await expect(sheet.locator('.code')).toHaveText('K7QM-4XPA');
    // Read out character by character.
    await expect(sheet.locator('.visually-hidden')).toHaveText('K 7 Q M, 4 X P A');
    await expect(sheet.locator('.address')).toHaveText('http://127.0.0.1:8795');
    await expect(sheet.getByText(/^Gilt bis \d\d:\d\d$/)).toBeVisible();
    // Two controls: copy and close.
    await expect(sheet.locator('button')).toHaveCount(2);
    if (browserName === 'chromium') {
      await sheet.locator('[data-action="pair.link.copy"]').click();
      await expect(page.getByText('Koppel-Link kopiert.')).toBeVisible();
      const copied = await page.evaluate(() => navigator.clipboard.readText());
      expect(copied).toBe('paigares://pair?s=http%3A%2F%2F127.0.0.1%3A8795&c=K7QM-4XPA');
    }
    await page.keyboard.press('Escape');
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(row).toBeFocused();
  });

  test('an expired code gives way to a message and Neuen Code zeigen; no timer stays', async ({
    page,
  }) => {
    await page.goto('/?mock=demo&server=shortcode#/settings');
    await page.locator('[data-action="device.pair"]').click();
    const sheet = page.locator('dialog[open]');
    await expect(sheet.locator('.code')).toBeVisible();
    const again = sheet.locator('[data-action="pair.code.new"]');
    await expect(again).toBeFocused({ timeout: 5000 });
    await expect(sheet).toContainText('Der Code ist abgelaufen.');
    await expect(sheet.locator('.code')).toHaveCount(0);
    await again.click();
    await expect(sheet.locator('.code')).toHaveText('R2DW-9HTC');
    await sheet.locator('[data-action="pair.close"]').click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
  });

  test('without a connection there is no code, and the section says so', async ({ page }) => {
    await page.goto('/?mock=demo&server=offline#/settings');
    await expect(page.getByText(/Zuhause ist gerade nicht erreichbar/)).toBeVisible();
    await expect(page.locator('[data-action="device.pair"]')).toHaveCount(0);
    await expect(page.locator('[data-action="pair.retry"]')).toBeVisible();
  });

  test('Trennen names the device, focuses Abbrechen, and the row goes', async ({ page }) => {
    await page.goto('/?mock=demo&server=ok#/settings');
    const rows = page.locator('.device');
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText('Dieses Gerät, gekoppelt am');
    const android = page.getByRole('button', { name: '„Android“ trennen' });
    await android.click();
    const dialog = page.locator('dialog[open]');
    await expect(dialog.getByRole('heading')).toHaveText('„Android“ trennen?');
    await expect(dialog.getByRole('button', { name: 'Abbrechen' })).toBeFocused();
    // Abbrechen changes nothing and returns to the button.
    await page.keyboard.press('Enter');
    await expect(rows).toHaveCount(3);
    await expect(android).toBeFocused();

    await android.click();
    await page.locator('dialog[open]').getByRole('button', { name: '„Android“ trennen' }).click();
    await expect(rows).toHaveCount(2);
    await expect(page.locator('[aria-live="polite"]').filter({ hasText: 'getrennt' })).toHaveText(
      '„Android“ ist getrennt.',
    );
    // Focus moves to the row that took its place.
    await expect(page.getByRole('button', { name: '„Windows“ trennen' })).toBeFocused();
  });

  test('Trennen on this device ends the pairing', async ({ page }) => {
    await page.goto('/?mock=demo&server=ok#/settings');
    await page.getByRole('button', { name: '„Dieses Gerät“ trennen' }).click();
    const dialog = page.locator('dialog[open]');
    await expect(dialog.getByRole('heading')).toHaveText('„Dieses Gerät“ trennen?');
    await expect(dialog).toContainText('Dieses Gerät synchronisiert danach nicht mehr.');
    await dialog.getByRole('button', { name: '„Dieses Gerät“ trennen' }).click();
    await expect(
      page.getByText('Nicht verbunden. Deine Notizen sind auf diesem Gerät.'),
    ).toBeVisible();
    await expect(page.locator('[data-action="server.connect"]')).toBeVisible();
    await expect(page.locator('.device')).toHaveCount(0);
  });

  test('a device the home server removed is told once, with the way back in', async ({ page }) => {
    await page.goto('/?mock=demo&server=revoked#/settings');
    await expect(page.getByText(/Dieses Gerät wurde von Zuhause getrennt/)).toBeVisible();
    await page.locator('[data-action="server.connect"]').click();
    await expect(page).toHaveURL(/#\/pair$/);
  });
});

test.describe('Koppeln: sizes, languages and accessibility', () => {
  for (const width of [360, 412, 800, 1280, 1920]) {
    test(`nothing scrolls sideways at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      for (const url of ['/?mock=demo#/pair', '/?mock=demo&server=ok#/settings']) {
        await page.goto(url);
        await page.locator('[data-action="pair.check"], [data-action="device.pair"]').waitFor();
        const overflow = await page.evaluate(
          () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow, url).toBeLessThanOrEqual(0);
      }
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] .code').waitFor();
      // Measured once the surface has come to rest.
      await page
        .locator('dialog[open]')
        .evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
      const box = await page.locator('dialog[open]').boundingBox();
      expect(box && box.x >= 0 && box.x + box.width <= width + 1).toBe(true);
    });
  }

  for (const scheme of ['light', 'dark'] as const) {
    test(`axe finds nothing serious, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.goto('/?mock=demo&server=codewrong#/pair');
      await page.getByLabel(/Adresse|Address/).fill('http://127.0.0.1:8795');
      await page.locator('[data-action="pair.check"]').click();
      await page.getByLabel('Code').fill('K7QM-4XPA');
      await page.locator('[data-action="pair.connect"]').click();
      await page.locator('.help.error').waitFor();
      expect(await serious(page)).toEqual([]);

      await page.goto('/?mock=demo&server=ok#/settings');
      await page.locator('[data-action="device.revoke"]').first().waitFor();
      expect(await serious(page)).toEqual([]);
      await page.locator('[data-action="device.pair"]').click();
      await page.locator('dialog[open] .code').waitFor();
      expect(await serious(page)).toEqual([]);
    });
  }

  test.describe('in English', () => {
    test.use({ locale: 'en-GB' });

    test('the flow reads in English', async ({ page }) => {
      await page.goto('/?mock=demo#/pair');
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Connect to home server');
      await page.getByLabel('Address').fill('http://127.0.0.1:8795');
      await page.locator('[data-action="pair.check"]').click();
      await expect(page.locator('[data-action="pair.connect"]')).toHaveText(
        'Connect to Zuhause (127.0.0.1:8795)',
      );
      await page.goto('/?mock=demo&server=ok#/settings');
      await expect(page.getByRole('button', { name: 'Unpair “Android”' })).toBeVisible();
    });
  });
});
