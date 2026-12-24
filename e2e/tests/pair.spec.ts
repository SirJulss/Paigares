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
/** The line under a field that is shown now: a mistake or who answered, else the hint. */
const lineOf = (page: Page, field: 'address' | 'code') =>
  page.locator(`[id$="-${field}-help"] p:not(.covered)`);

/** Whether the element is what a pointer at its centre would hit: on top, not covered. */
async function onTop(page: Page, selector: string) {
  return page.locator(selector).evaluate((el) => {
    const box = el.getBoundingClientRect();
    const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    return hit !== null && (el === hit || el.contains(hit));
  });
}

/**
 * The page's layout: top edge and height of the fields' lines, and top edge, height and width of
 * the one button, so a new label or a busy look that changed its size shows too.
 */
async function layout(page: Page) {
  return page.evaluate(() =>
    ['[id$="-address-help"]', '[id$="-code-help"]', 'main .foot button'].map((selector) => {
      const box = document.querySelector(selector)?.getBoundingClientRect();
      return box ? [Math.round(box.top), Math.round(box.height), Math.round(box.width)] : null;
    }),
  );
}

/** Where the surface's two buttons are: Schließen and the main action. */
async function footer(page: Page) {
  return page.evaluate(() =>
    ['[data-action="pair.close"]', '.buttons > button:not([data-action="pair.close"])'].map(
      (selector) => {
        const box = document.querySelector(`dialog[open] ${selector}`)?.getBoundingClientRect();
        return box ? [box.x, box.y, box.width, box.height].map(Math.round) : null;
      },
    ),
  );
}

/** Opens the connected section once, so the UI has seen the device list. */
async function listOnce(page: Page) {
  await page.goto('/?mock=demo&server=ok#/settings');
  await expect(page.locator('.devices .device')).toHaveCount(3);
}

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

    // One line above the fields says where address and code come from; the path stays on one
    // line, and the server command is set apart.
    const intro = page.locator('main .intro');
    await expect(intro).toContainText('Weiteres Gerät koppeln');
    expect(await intro.textContent()).toContain('Einstellungen\u00a0›\u00a0Heimserver');
    await expect(intro.locator('code')).toHaveText('paigares pair');
    await expect(lineOf(page, 'code')).toHaveText('8 Zeichen, gilt 10 Minuten.');
    // The address field has the focus; the button says what it will do.
    await expect(address(page)).toBeFocused();
    await expect(page.locator('[data-action="pair.check"]')).toHaveText('Heimserver prüfen');
    const before = await layout(page);
    await page.keyboard.type('127.0.0.1:8795');
    // Leaving the field asks the home server who it is: its answer in the address line, the
    // button's new label, and the same words in the live region. Focus stays where it went.
    await page.keyboard.press('Tab');
    const answered = lineOf(page, 'address');
    await expect(answered).toHaveText(
      'Heimserver „Zuhause“ antwortet. Beim Verbinden werden 7 Kurse hochgeladen. Danach hast du sie auf jedem Gerät.',
    );
    await expect(page.locator('main [role="status"]')).toHaveText(
      /^Heimserver „Zuhause“ antwortet\./,
    );
    await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
    await expect(code(page)).toBeFocused();
    // The answer takes the hint's place: nothing on the page moved, and the button kept its
    // width under its new label.
    expect(await layout(page)).toEqual(before);
    await page.keyboard.type('k7qm-4xpa');
    // Typing the code keeps the answer; Enter runs the one button.
    await expect(answered).toContainText('Zuhause');
    const connect = page.locator('[data-action="pair.connect"]');
    await expect(connect).toHaveText('Mit Zuhause verbinden');
    await page.keyboard.press('Enter');

    const title = page.getByRole('heading', { level: 1, name: 'Verbunden mit Zuhause' });
    await expect(title).toBeFocused();
    await expect(page.getByText('7 Kurse werden hochgeladen.')).toBeVisible();
    await expect(
      page.getByText(/Dieses Gerät steht jetzt unter Einstellungen\s›\sHeimserver\./),
    ).toBeVisible();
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
    await expect(lineOf(page, 'address')).toContainText('Heimserver „Zuhause“ antwortet.');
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

  test('a failed check on leaving the address keeps focus in the code and says why', async ({
    page,
  }) => {
    await page.goto('/?mock=demo#/pair');
    await address(page).fill('http://192.168.1.5:8795');
    await page.keyboard.press('Tab');
    await expect(address(page)).toHaveAttribute('aria-invalid', 'true');
    // Focus stays where the user went; the live region says what is wrong.
    await expect(code(page)).toBeFocused();
    await expect(page.locator('main [role="status"]')).toHaveText(/^Diese Adresse braucht https:/);
  });

  test('mistakes show under their field before any request, and go with the next key', async ({
    page,
  }) => {
    await page.goto('/?mock=demo#/pair');
    await expect(address(page)).toBeVisible();
    const before = await layout(page);
    await page.locator('[data-action="pair.check"]').click();
    await expect(address(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('.help .error')).toHaveText(
      'Gib die Adresse deines Heimservers ein.',
    );
    await address(page).fill('http://192.168.1.5:8795');
    await expect(page.locator('.help .error')).toHaveCount(0);
    await page.locator('[data-action="pair.check"]').click();
    // The way on in one sentence: the home server's own computer, with its loopback address.
    await expect(page.locator('.help .error')).toHaveText(
      'Diese Adresse braucht https://. Verbinde vorerst Paigares auf dem Computer des Heimservers, dort mit http://127.0.0.1.',
    );
    // The mistake takes the hint's place: nothing moved.
    expect(await layout(page)).toEqual(before);
    // The error is tied to its field, and the hint it covers is not read with it.
    const described = await address(page).getAttribute('aria-describedby');
    const description = await address(page).evaluate((el) => {
      const id = el.getAttribute('aria-describedby') ?? '';
      const help = document.getElementById(id);
      return [...(help?.querySelectorAll('p') ?? [])]
        .filter((p) => getComputedStyle(p).visibility !== 'hidden')
        .map((p) => p.textContent?.trim())
        .join(' ');
    });
    expect(described).toBeTruthy();
    expect(description).toMatch(/^Diese Adresse braucht https:\/\/\./);

    await address(page).fill('http://127.0.0.1:8795');
    await page.locator('[data-action="pair.check"]').click();
    await code(page).fill('K7QM-4XP0');
    await page.locator('[data-action="pair.connect"]').click();
    await expect(code(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(page.locator('.help .error')).toHaveText(
      'Der Code hat 8 oder 16 Zeichen aus Buchstaben und Ziffern.',
    );
    expect(await layout(page)).toEqual(before);
    // Editing the address takes the answer away again: it belonged to the old address.
    await address(page).fill('http://127.0.0.1:9000');
    await expect(lineOf(page, 'address')).toHaveText(/^Zum Beispiel https:\/\//);
    await expect(page.locator('[data-action="pair.check"]')).toBeVisible();
  });

  for (const [server, message] of [
    ['codewrong', 'Der Code stimmt nicht. Prüfe ihn auf dem anderen Gerät. Noch 3 Versuche.'],
    ['codeexpired', 'Der Code ist abgelaufen. Zeige auf dem anderen Gerät einen neuen Code.'],
    ['codeused', 'Der Code wurde schon benutzt. Zeige auf dem anderen Gerät einen neuen Code.'],
    [
      'ratelimit',
      'Gerade kommen zu viele falsche Codes an. Zeige auf dem anderen Gerät einen neuen Code, er hat dann 16 Zeichen.',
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
      await expect(page.locator('.help .error')).toHaveText(message);
      await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
      await expect(code(page)).toBeFocused();
      // The code is selected for retyping.
      const selected = await code(page).evaluate(
        (el: HTMLInputElement) => el.selectionEnd === el.value.length && el.selectionStart === 0,
      );
      expect(selected).toBe(true);
      // The 16-character code of a flooded home server fits the same field.
      await code(page).fill('K7QM-4XPA-K7QM-4XPA');
      await expect(page.locator('.help .error')).toHaveCount(0);
    });
  }

  test('an unreachable home server keeps the form and offers to try again', async ({ page }) => {
    await page.goto('/?mock=demo&server=unreachable#/pair');
    await expect(address(page)).toBeVisible();
    const before = await layout(page);
    await address(page).fill('http://127.0.0.1:8795');
    // Leaving the address field asks the home server, which does not answer.
    await code(page).fill('K7QM-4XPA');
    // The message names the address it tried, in the address line.
    const line = lineOf(page, 'address');
    await expect(line).toContainText('Keine Antwort von http://127.0.0.1:8795.');
    await expect(line).toContainText('Deine Notizen sind auf diesem Gerät sicher.');
    await expect(page.locator('main [role="status"]')).toContainText('Keine Antwort von');
    await expect(address(page)).toHaveValue('http://127.0.0.1:8795');
    await expect(code(page)).toHaveValue('K7QM-4XPA');
    // The address is the field at fault, as with a mistake in it; leaving the field kept the
    // focus where it went.
    await expect(address(page)).toHaveAttribute('aria-invalid', 'true');
    await expect(code(page)).toBeFocused();
    // One button on the page, as wide as before: it now tries again.
    await expect(page.locator('main button[type="submit"]')).toHaveCount(0);
    expect(await layout(page)).toEqual(before);
    await page.locator('[data-action="pair.retry"]').click();
    await expect(line).toContainText('Keine Antwort von http://127.0.0.1:8795.');
    // A sent retry that fails again takes focus to the address, the field to fix.
    await expect(address(page)).toBeFocused();
    await expect(address(page)).toHaveAttribute('aria-invalid', 'true');
    // Editing the address clears the mark.
    await page.keyboard.type('1');
    await expect(address(page)).not.toHaveAttribute('aria-invalid', 'true');
  });

  test('a slow check says so after a moment and ‹ leads back to Einstellungen', async ({
    page,
  }) => {
    await page.goto('/?mock=demo&latency=1200#/pair');
    await address(page).fill('http://127.0.0.1:8795');
    const before = await layout(page);
    const button = page.locator('[data-action="pair.check"]');
    await button.click();
    // The wait shows in the button itself, which does nothing more while it lasts; nothing is
    // inserted above it, and the live region says it.
    await expect(button).toHaveText('Prüft …');
    await expect(button).toHaveAttribute('aria-disabled', 'true');
    // Besides the words, a ring says it is busy.
    await expect(button.locator('.ring svg')).toBeVisible();
    await expect(page.locator('main [role="status"]')).toHaveText('Paigares prüft den Heimserver.');
    expect(await layout(page)).toEqual(before);
    await expect(address(page)).toBeEditable();
    await expect(page.locator('main .foot button')).toHaveText('Mit Zuhause verbinden', {
      timeout: 4000,
    });
    await page.locator('[data-action="nav.back"]').click();
    await expect(page).toHaveURL(/#\/settings$/);
    // And from there back to where Einstellungen was opened, not into the form again.
    await page.locator('[data-action="nav.back"]').click();
    await expect(page).toHaveURL(/#\/$/);
  });
});

test.describe('Mit Heimserver verbinden, wide', () => {
  test.use({ locale: 'de-DE' });

  for (const width of [800, 1280]) {
    test(`the one button keeps its width in every state at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto('/?mock=demo&latency=500#/pair');
      const button = page.locator('main .foot button');
      const widths = new Set<number>();
      // Text and width in one step: a busy state lasts 500 ms, and a slow browser measured the
      // button after it was gone.
      const measure = async (text?: string) => {
        const width = await page.waitForFunction((wanted) => {
          const el = document.querySelector('main .foot button');
          if (!el || (wanted && el.textContent?.trim() !== wanted)) return null;
          return el.getBoundingClientRect().width || null;
        }, text);
        widths.add(Math.round((await width.jsonValue()) ?? 0));
      };
      await expect(button).toBeVisible();
      await measure();
      await address(page).fill('http://127.0.0.1:8795');
      await button.click();
      await measure('Prüft …');
      await measure('Mit Zuhause verbinden');
      await code(page).fill('K7QM-4XPA');
      await button.click();
      await measure('Verbindet …');
      expect([...widths]).toHaveLength(1);
    });
  }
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
    await expect(row).toHaveText('Weiteres Gerät koppeln');
    await expect(row.locator('svg')).toHaveCount(1);
    const sheet = page.locator('dialog[open]');
    await expect(sheet.getByRole('heading', { name: 'Weiteres Gerät koppeln' })).toBeVisible();
    await expect(sheet.locator('.code')).toHaveText('K7QM-4XPA');
    // Read out character by character.
    await expect(sheet.locator('dd .visually-hidden')).toHaveText('K 7 Q M, 4 X P A');
    await expect(sheet.locator('.address')).toHaveText('http://127.0.0.1:8795');
    await expect(sheet.getByText(/^Gilt bis \d\d:\d\d$/)).toBeVisible();
    // Two controls: copy and close.
    await expect(sheet.locator('button')).toHaveCount(2);
    // Test 2's home server is on this computer: a warning says so and what other devices need.
    const warning = sheet.locator('.local');
    await expect(warning).toContainText(
      'Vorerst kann sich nur Paigares auf diesem Computer verbinden.',
    );
    await expect(warning).toContainText('Andere Geräte kommen über Tailscale mit https:// dazu');
    if (browserName === 'chromium') {
      const copy = sheet.locator('[data-action="pair.link.copy"]');
      await copy.click();
      // The confirmation is in the open dialog, so it is drawn above the page and not inert:
      // seen on the button that was pressed (and on top where it is), heard through the
      // dialog's own live region.
      await expect(copy).toHaveText('Koppel-Link kopiert', { useInnerText: true });
      await expect(copy).toHaveAccessibleName('Koppel-Link kopiert');
      expect(await onTop(page, 'dialog[open] [data-action="pair.link.copy"]')).toBe(true);
      await expect(sheet.locator('[role="status"]')).toHaveText('Koppel-Link kopiert');
      const copied = await page.evaluate(() => navigator.clipboard.readText());
      expect(copied).toBe('paigares://pair?s=http%3A%2F%2F127.0.0.1%3A8795&c=K7QM-4XPA');
      // After a moment the button names its action again.
      await expect(copy).toHaveText('Koppel-Link kopieren', { timeout: 4000, useInnerText: true });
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
    const shown = await sheet.boundingBox();
    const again = sheet.locator('[data-action="pair.code.new"]');
    await expect(again).toBeFocused({ timeout: 5000 });
    await expect(sheet).toContainText('Der Code ist abgelaufen.');
    await expect(sheet.locator('[role="status"]')).toHaveText('Der Code ist abgelaufen.');
    await expect(sheet.locator('.code')).toHaveCount(0);
    // The surface keeps its size: only what sits in the code's place changed.
    expect((await sheet.boundingBox())?.height).toBe(shown?.height);
    await again.click();
    await expect(sheet.locator('.code')).toHaveText('R2DW-9HTC');
    await sheet.locator('[data-action="pair.close"]').click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
  });

  test('the buttons keep their places while the code loads, shows, expires or does not come', async ({
    page,
  }) => {
    await page.goto('/?mock=demo&server=shortcode&latency=500#/settings');
    await page.locator('[data-action="device.pair"]').click();
    const sheet = page.locator('dialog[open]');
    const main = sheet.locator('.buttons > button:not([data-action="pair.close"])');
    // Loading: Koppel-Link kopieren holds its place, but cannot be pressed yet.
    await sheet.locator('.skeleton').waitFor();
    await expect(main).toHaveAccessibleName('Koppel-Link kopieren');
    await expect(main).toHaveAttribute('aria-disabled', 'true');
    await expect(main).toBeDisabled();
    const loading = await footer(page);
    await sheet.locator('.code').waitFor();
    await expect(main).not.toHaveAttribute('aria-disabled', 'true');
    expect(await footer(page)).toEqual(loading);
    // Expired: the same place says Neuen Code zeigen.
    await expect(main).toHaveAccessibleName('Neuen Code zeigen', { timeout: 5000 });
    expect(await footer(page)).toEqual(loading);
    // No code: the same place says Erneut versuchen, and the reassurance is said only once.
    await page.evaluate(() => {
      const mock = (
        globalThis as unknown as {
          paigaresMock: { call: (name: string, args: object) => Promise<unknown> };
        }
      ).paigaresMock;
      const call = mock.call.bind(mock);
      mock.call = (name, args) =>
        name === 'server.pair_code' ? Promise.reject(new Error('offline')) : call(name, args);
    });
    await main.click();
    await expect(main).toHaveAccessibleName('Erneut versuchen');
    expect(await footer(page)).toEqual(loading);
    await expect(sheet).not.toContainText('Deine Notizen');
  });

  test('on a phone the surface keeps one size while the code loads, shows or does not come', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await page.goto('/?mock=demo&server=ok&latency=600#/settings');
    const row = page.locator('[data-action="device.pair"]');
    await row.click();
    const sheet = page.locator('dialog[open]');
    await sheet.locator('.skeleton').waitFor();
    await sheet.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    const loading = await sheet.boundingBox();
    await sheet.locator('.code').waitFor();
    const ready = await sheet.boundingBox();
    expect(ready?.height).toBe(loading?.height);
    await page.keyboard.press('Escape');

    // No code: the message says so without contradicting "Verbunden" behind the surface.
    await page.evaluate(() => {
      const mock = (
        globalThis as unknown as {
          paigaresMock: { call: (name: string, args: object) => Promise<unknown> };
        }
      ).paigaresMock;
      const call = mock.call.bind(mock);
      mock.call = (name, args) =>
        name === 'server.pair_code' ? Promise.reject(new Error('offline')) : call(name, args);
    });
    await row.click();
    await sheet.locator('[data-action="pair.retry"]').waitFor();
    await expect(sheet).toContainText('Gerade kam kein Code vom Heimserver.');
    await expect(sheet).not.toContainText('Ohne Verbindung');
    await expect(sheet).not.toContainText('Deine Notizen');
    await expect(sheet.locator('[role="status"]')).toHaveText(
      'Gerade kam kein Code vom Heimserver.',
    );
    await sheet.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    expect((await sheet.boundingBox())?.height).toBe(ready?.height);
  });

  test('on a phone a device row is one target with a chevron, and no Trennen in it', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await page.goto('/?mock=demo&server=ok#/settings');
    const rows = page.locator('.devices .device');
    await expect(rows).toHaveCount(3);
    await expect(page.locator('.devices')).not.toContainText('Trennen');
    for (const index of [0, 1, 2]) {
      await expect(rows.nth(index).getByRole('button')).toHaveCount(1);
      // The whole row answers a tap: what a finger hits at the chevron is the row's button.
      const hit = await rows.nth(index).evaluate((row) => {
        row.scrollIntoView({ block: 'center' });
        const chevron = row.querySelector('.chevron')?.getBoundingClientRect();
        if (!chevron) return false;
        const at = document.elementFromPoint(chevron.x + chevron.width / 2, chevron.y + 4);
        return at === row.querySelector('button');
      });
      expect(hit).toBe(true);
      const box = await rows.nth(index).boundingBox();
      const chevron = await rows.nth(index).locator('.chevron').boundingBox();
      expect(box && box.height).toBeLessThanOrEqual(76);
      expect(box && box.height).toBeGreaterThanOrEqual(48);
      expect(box && chevron && chevron.x + chevron.width).toBeGreaterThan(
        (box?.x ?? 0) + (box?.width ?? 0) - 16,
      );
    }
  });

  test('without a connection the list stays read-only with the last sync, and retrying is quiet', async ({
    page,
  }) => {
    await listOnce(page);
    await page.goto('/?mock=demo&server=offline#/settings');
    await expect(
      page.getByText(
        /^Zuhause ist gerade nicht erreichbar, zuletzt synchronisiert .+\. Paigares versucht es weiter/,
      ),
    ).toBeVisible();
    await expect(page.locator('[data-action="device.pair"]')).toHaveCount(0);
    // The devices as last seen, to read, not to tap.
    await expect(page.locator('.devices .device')).toHaveCount(3);
    await expect(page.locator('.devices button')).toHaveCount(0);
    await expect(page.locator('.devices')).toContainText('Android');
    // Paigares tries by itself: Erneut versuchen is a text action, not a filled button.
    const retry = page.locator('[data-action="pair.retry"]');
    await expect(retry).toBeVisible();
    await expect(retry).toHaveClass(/\blink\b/);
  });

  test('without a connection and no list seen yet, the section says so', async ({ page }) => {
    await page.goto('/?mock=demo&server=offline#/settings');
    await expect(page.getByText(/Zuhause ist gerade nicht erreichbar/)).toBeVisible();
    await expect(
      page.getByText('Ohne Verbindung zum Heimserver ist die Geräteliste nicht da.'),
    ).toBeVisible();
  });

  test('tapping a row names the device, focuses Abbrechen, and the row goes', async ({ page }) => {
    await page.goto('/?mock=demo&server=ok#/settings');
    const rows = page.locator('.device');
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText('Dieses Gerät');
    await expect(rows.nth(0)).toContainText(/Linux, seit \d\d\.\d\d\.\d{4}/);
    // The row is the target; its name says what tapping it does.
    const android = page.getByRole('button', { name: '„Android“ trennen' });
    await expect(android).toContainText('Android');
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

  test('the own row leaves the home server, in its own words', async ({ page }) => {
    await page.goto('/?mock=demo&server=ok#/settings');
    await page.getByRole('button', { name: 'Dieses Gerät von Zuhause trennen' }).click();
    const dialog = page.locator('dialog[open]');
    await expect(dialog.getByRole('heading')).toHaveText('Dieses Gerät von Zuhause trennen?');
    await expect(dialog).toContainText('Dieses Gerät synchronisiert danach nicht mehr.');
    await dialog.getByRole('button', { name: 'Von Zuhause trennen' }).click();
    await expect(page.locator('[aria-live="polite"]').filter({ hasText: 'getrennt' })).toHaveText(
      'Dieses Gerät ist von Zuhause getrennt.',
    );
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
      await page.locator('.help .error').waitFor();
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
      await expect(page.locator('[data-action="pair.connect"]')).toHaveText('Connect to Zuhause');
      await page.goto('/?mock=demo&server=ok#/settings');
      await expect(page.getByRole('button', { name: 'Unpair “Android”' })).toBeVisible();
    });
  });
});
