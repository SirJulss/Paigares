// The editor against the MockBackend, for the follow-ups to the Test 1 rework (13 December 2026)
// around saving and undo:
// - what the core announces during a stroke (preferences changed elsewhere) reaches the window's
//   state and the screen at the lift, not under the pen;
// - Rückgängig acts on the stroke the person sees as last, also while that stroke is still on
//   its way to the core or waits for another try, from the bar and with a two-finger tap alike;
// - a toast's action runs once, also when the toast stays on screen under the pen;
// - when saving works again, only the notice about it goes, not whatever toast is showing;
// - a page sent to the trash while a stroke waits for its save comes after that stroke in the
//   journal, so Rückgängig brings the page back;
// - while a stroke waits for its save nothing on the screen answers a press, so people press
//   again: several presses of Rückgängig are one undo (of that stroke, and nothing older), a
//   Wiederholen takes the waiting undo back, and a page is sent to the trash once.
// - a stroke written on a new page while the undo of that page's first stroke is under way is
//   saved: the undo takes the page along, and the stroke behind it makes the page again (review
//   finding core-1 of 13 December 2026). The view stays with it, and it is on the screen also
//   when its save needed a second try.
// - the review of 14 December 2026 (ui-save-1, 2, 4, 5 and 6, the block at the end): a step
//   pressed while the pen is down comes after the stroke of that contact; a page that comes
//   back from the trash shows its ink; a stroke saved after its editor closed shows in the one
//   that is open; the notice that saving fails comes back while strokes queue unsaved; a stroke
//   the core refused leaves the screen and is not called safe.
// - the recheck of that review: when the refused stroke was to make the page, the stroke written
//   right after it makes the page instead and is saved while the core's "no such page" is still
//   on its way or waits for the pen to lift. It stays on the screen; only the refused one goes.
// Each of these tests failed before its fix. One more is a check without a fix: ink that
// Wiederholen brings back while the pen is down again appears at the lift (the ink engine holds
// it back itself). `editor-probe.ts` holds the pen and the probe between the UI and the mock.

import { expect, test, type CDPSession, type Page } from '@playwright/test';
import {
  around,
  calls,
  core,
  count,
  dash,
  editorReady,
  fingerTap,
  hold,
  inkOf,
  mutations,
  newCourse,
  pagesOf,
  path,
  placeOf,
  probe,
  saved,
  setFaults,
  shot,
  stillShot,
  type Clip,
} from './editor-probe';

// The pen and the fingers come through CDP, which only Chromium has.
test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

const SAVE_NOTICE = 'Die letzte Änderung ist noch nicht gespeichert.';

interface Stage {
  x: number;
  y: number;
  width: number;
  height: number;
  /** Where the tests write: left of the middle, clear of the toast. */
  left: number;
}

async function stageOf(page: Page): Promise<Stage> {
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  return { ...stage, left: stage.x + stage.width * 0.3 };
}

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  return errors;
}

/** The undo and redo calls and the saves the UI made, in order. */
async function stepsAndSaves(page: Page): Promise<string[]> {
  return (await calls(page)).map((c) => c.op).filter((op) => /^(ink\.add|edit\.)/.test(op));
}

/** A second page: the foot of page 1 scrolls off, and a stroke on the empty page makes it real. */
async function writeSecondPage(page: Page, cdp: CDPSession, stage: Stage): Promise<void> {
  await page.mouse.move(stage.left, stage.y + 300);
  await page.mouse.wheel(0, stage.width * 1.45);
  await path(cdp, dash(stage.left, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1, 1]);
}

/** ⋮, Seite in den Papierkorb: the page at the top of the view goes, and its undo chip shows. */
async function trashPageTwo(page: Page): Promise<void> {
  await page.locator('[data-action="more.open"]').click();
  await page.getByRole('menuitem', { name: 'Seite in den Papierkorb' }).click();
  await expect(page.locator('.toast')).toContainText('Seite 2 liegt im Papierkorb.');
  await expect.poll(() => saved(page)).toEqual([1]);
}

// ----- pen down: nothing the core announces becomes state or DOM -----

test.describe('with a pen', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 } });

  test('preferences changed elsewhere during a stroke reach the screen at the lift', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    const html = page.locator('html');
    const dot = page.locator('[data-action="pen.main"] .dot');
    const dotColour = () => dot.evaluate((el) => getComputedStyle(el).backgroundColor);
    const theme = await html.getAttribute('data-theme');
    expect(theme).toBe('paigares-light');
    const ink = await dotColour();

    await probe(page);
    // While the pen is down, Einstellungen in another window picks the dark appearance and
    // turns the Stift red: the core tells this window with `prefs_changed`.
    const prefs = await core<{ pen: { kind: string; ink: string; width: number } }>(
      page,
      'prefs.get',
    );
    const pen = { ...prefs.pen, ink: 'red' };
    await hold(page, cdp, stage.left, stage.y + 420, 1200, async () => {
      await core(page, 'prefs.set', { appearance: 'dark', pen });
      // The event has arrived; the pen is still down.
      await page.waitForTimeout(100);
      expect(await html.getAttribute('data-theme')).toBe(theme);
      expect(await dotColour()).toBe(ink);
    });

    // After the lift the theme and the pen follow.
    await expect(html).toHaveAttribute('data-theme', 'paigares-dark');
    await expect.poll(dotColour).not.toBe(ink);
    await expect.poll(() => saved(page)).toEqual([1]);
    expect({
      calls: (await calls(page)).filter((c) => c.down).map((c) => c.op),
      mutations: await mutations(page),
    }).toEqual({ calls: [], mutations: [] });
    expect(errors).toEqual([]);
  });

  test('ink that Wiederholen brings back is put on the page at the lift, not under the pen', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    const second = around(stage.left, stage.y + 420);
    const blank = await stillShot(page, second);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await path(cdp, dash(stage.left, stage.y + 420));
    await expect.poll(() => saved(page)).toEqual([2]);
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(() => saved(page)).toEqual([1]);
    await expect.poll(async () => (await shot(page, second)).equals(blank)).toBe(true);

    // Wiederholen: the editor asks the core for the stroke's ink, and the answer takes 1.5 s.
    // The person writes on meanwhile.
    await probe(page, { late: { 'ink.strokes': 1500 } });
    await page.locator('[data-action="edit.redo"]').click();
    await expect.poll(() => count(page, 'ink.strokes')).toBe(1);
    await hold(page, cdp, stage.left, stage.y + 590, 2600, async () => {
      // The answer has arrived; the pen is still down, and the page is as it was.
      await page.waitForTimeout(2000);
      expect((await shot(page, second)).equals(blank)).toBe(true);
    });

    // After the lift the stroke is back.
    await expect.poll(async () => (await shot(page, second)).equals(blank)).toBe(false);
    await expect.poll(() => saved(page)).toEqual([3]);
    expect({
      calls: (await calls(page)).filter((c) => c.down).map((c) => c.op),
      mutations: await mutations(page),
    }).toEqual({ calls: [], mutations: [] });
    expect(errors).toEqual([]);
  });

  // ----- a toast's action runs once -----

  test('Rückgängig in a toast, pressed twice under the pen, runs once and at the lift', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);
    await trashPageTwo(page);
    const chip = page.locator('.toast').getByRole('button', { name: 'Rückgängig' });
    await expect(chip).toBeVisible();

    await probe(page);
    // The pen rests on the page. The toast stays as it is under the pen, with its button: the
    // keyboard presses it twice.
    await hold(page, cdp, stage.left, stage.y + 420, 900, async () => {
      await chip.focus();
      await page.keyboard.press('Enter');
      await page.keyboard.press('Enter');
      await expect(chip).toBeVisible();
    });

    // One press counts, and it takes its place at the lift, behind the stroke of this contact
    // (review finding ui-save-1 of 14 December 2026). That stroke is saved first and is the
    // newest step then, so the chip restores its page instead of undoing: page 2 is back with
    // its stroke, the new stroke stays, and no second press takes anything else back.
    await expect.poll(() => count(page, 'trash.restore')).toBe(1);
    await expect.poll(async () => (await saved(page)).reduce((a, b) => a + b, 0)).toBe(3);
    await page.waitForTimeout(300);
    expect(
      (await calls(page)).map((c) => c.op).filter((op) => /^(ink\.add|edit\.|trash\.)/.test(op)),
    ).toEqual(['ink.add', 'trash.restore']);
    expect((await pagesOf(page)).length).toBeGreaterThanOrEqual(2);
    expect((await calls(page)).filter((c) => c.down).map((c) => c.op)).toEqual([]);
    expect(await mutations(page)).toEqual([]);
    // The toast goes once the pen has been up for its quiet time.
    await expect(page.locator('.toast')).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  // ----- "works again" closes only its own toast -----

  test('when saving works again its notice goes, and another toast shown meanwhile stays', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);

    // Saving fails: the stroke stays on screen and the notice says so.
    await probe(page, { adds: 'retry', refuse: ['prefs.set'] });
    await path(cdp, dash(stage.left, stage.y + 420));
    const toast = page.locator('.toast');
    await expect(toast).toContainText(SAVE_NOTICE);

    // The person picks a pen colour, and the core refuses that: the error takes the notice's
    // place. Errors stay until they are closed.
    await page.locator('[data-action="pen.main"]').click();
    await page.getByRole('dialog').getByRole('radio', { name: 'Rot' }).click({ force: true });
    await expect(toast).toContainText('Das hat nicht geklappt.');
    await page.keyboard.press('Escape');

    // Saving works again: the stroke is saved at the next try.
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([2]);
    await page.waitForTimeout(300);
    // The error about the pen is not the save notice: it is still there.
    await expect(toast).toContainText('Das hat nicht geklappt.');
    await toast.getByRole('button', { name: 'Schließen' }).click();
    await expect(toast).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  // ----- the editor's journal commands pass the save queue too -----

  test('a page sent to the trash while a stroke waits for its save: Rückgängig brings the page back', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);

    // Back on page 1 saving fails: the stroke stays on screen and waits for its next try.
    await page.mouse.wheel(0, -stage.width * 1.45);
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 420));
    const toast = page.locator('.toast');
    await expect(toast).toContainText(SAVE_NOTICE);

    // Page 2 is to go to the trash. The stroke before it is not saved yet, so the page waits:
    // the journal keeps the order in which the person acted.
    await page.mouse.wheel(0, stage.width * 1.45);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Seite in den Papierkorb' }).click();
    await page.waitForTimeout(300);
    expect(await count(page, 'page.trash')).toBe(0);
    expect(await saved(page)).toEqual([1, 1]);

    // Saving works again: the stroke is saved, then the page goes, and its toast shows.
    await setFaults(page, {});
    await expect(toast).toContainText('Seite 2 liegt im Papierkorb.', { timeout: 20_000 });
    expect(await saved(page)).toEqual([2]);
    const order = (await calls(page))
      .map((c) => c.op)
      .filter((op) => /^(ink\.add|page\.trash)$/.test(op));
    expect(order.slice(-2)).toEqual(['ink.add', 'page.trash']);

    // The toast's Rückgängig takes back the last thing the person did: page 2 is back, and the
    // stroke on page 1 stays.
    await toast.getByRole('button', { name: 'Rückgängig' }).click();
    await expect.poll(() => saved(page)).toEqual([2, 1]);
    expect(errors).toEqual([]);
  });

  test('the toast of a trashed page brings that page back, also after a stroke', async ({
    page,
  }) => {
    // Review finding ui-screens-2 of 14 December 2026: the toast's Rückgängig took back the
    // newest step, the stroke written after the trash, and left the page in the trash.
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);
    await trashPageTwo(page);
    const chip = page.locator('.toast').getByRole('button', { name: 'Rückgängig' });

    // The lecturer goes on: one more stroke on page 1, saved, while the toast stays.
    await page.mouse.wheel(0, -stage.width * 1.45);
    await path(cdp, dash(stage.left, stage.y + 420));
    await expect.poll(() => saved(page)).toEqual([2]);
    await chip.click();

    // Page 2 is back with its stroke, and the new stroke on page 1 stays.
    await expect.poll(() => saved(page)).toEqual([2, 1]);
    await page.waitForTimeout(300);
    expect(await saved(page)).toEqual([2, 1]);
    expect(errors).toEqual([]);
  });

  test('Seite in den Papierkorb chosen twice while a stroke waits for its save sends the page once', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);

    // Saving fails; the stroke on page 2 waits for its next try.
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 420));
    const toast = page.locator('.toast');
    await expect(toast).toContainText(SAVE_NOTICE);

    // The page is to go. It waits behind the stroke and nothing shows, so the person chooses
    // the command again.
    for (let i = 0; i < 2; i++) {
      await page.locator('[data-action="more.open"]').click();
      await page.getByRole('menuitem', { name: 'Seite in den Papierkorb' }).click();
      await page.waitForTimeout(200);
    }
    expect(await count(page, 'page.trash')).toBe(0);

    // Saving works again: the page goes once, and its toast with Rückgängig is what shows, not
    // an error about a page that is in the trash already.
    await setFaults(page, {});
    await expect(toast).toContainText('Seite 2 liegt im Papierkorb.', { timeout: 20_000 });
    await page.waitForTimeout(300);
    expect(await count(page, 'page.trash')).toBe(1);
    await expect(toast).toContainText('Seite 2 liegt im Papierkorb.');
    await toast.getByRole('button', { name: 'Rückgängig' }).click();
    await expect.poll(() => saved(page)).toEqual([1, 2]);
    expect(errors).toEqual([]);
  });

  // ----- a stroke behind the undo that takes its page along -----

  test("a stroke written on a new page while the undo of that page's first stroke is under way is saved", async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);
    const before = await pagesOf(page);
    const paper = await stillShot(page, around(stage.left, stage.y + 420));

    // Rückgängig takes back the first stroke of page 2, and the core is slow with it. The
    // person already writes the next stroke on that page: it waits behind the undo. The core
    // removes the empty page with the undo, and the stroke is sent right behind. (An undo
    // pressed while the pen is down comes after the stroke of that contact instead: review
    // finding ui-save-1 of 14 December 2026, tested below.)
    await probe(page, { slow: { 'edit.undo': 1200 } });
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(() => count(page, 'edit.undo')).toBe(1);
    await path(cdp, dash(stage.left, stage.y + 420));
    await expect.poll(() => count(page, 'ink.add'), { timeout: 8000 }).toBe(1);
    await expect.poll(async () => (await calls(page)).some((c) => c.op === 'page.list')).toBe(true);
    await page.waitForTimeout(400);
    expect(await stepsAndSaves(page)).toEqual(['edit.undo', 'ink.add']);

    // The first stroke of page 2 is undone and the stroke of this contact is saved: page 2 is
    // there again under its id, with that one stroke, and page 1 is as it was.
    const after = await pagesOf(page);
    expect(after.map((p) => [p.id, p.strokes])).toEqual([
      [before[0]?.id, 1],
      [before[1]?.id, 1],
    ]);
    expect(after[1]?.ink_bottom).not.toBe(before[1]?.ink_bottom);
    // No notice about a change that was not saved. The view stays with the stroke: it is still
    // where it was written, and the next stroke below it goes to the same page.
    await expect(page.locator('.toast')).toHaveCount(0);
    expect((await shot(page, around(stage.left, stage.y + 420))).equals(paper)).toBe(false);
    await path(cdp, dash(stage.left, stage.y + 520));
    await expect.poll(() => saved(page)).toEqual([1, 2]);
    expect(errors).toEqual([]);
  });

  test('such a stroke is on its page again when its save needed a second try', async ({ page }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await writeSecondPage(page, cdp, stage);
    const paper = await stillShot(page, around(stage.left, stage.y + 420));

    // The undo is slow again, and the first try to save the stroke written behind it fails.
    // Meanwhile the page list is read behind the undo: the core has no page 2 at that moment,
    // and the editor takes the page off the screen.
    await probe(page, { firstAdd: 'retry', slow: { 'edit.undo': 1200 } });
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(() => count(page, 'edit.undo')).toBe(1);
    await path(cdp, dash(stage.left, stage.y + 420));
    // The second try saves the stroke and makes page 2 again, and the stroke shows on it.
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1, 1]);
    await expect
      .poll(async () => (await shot(page, around(stage.left, stage.y + 420))).equals(paper))
      .toBe(false);
    await expect(page.locator('.toast')).toHaveCount(0);
    expect(errors).toEqual([]);
  });
});

// ----- undo and redo pass the save queue -----

interface UndoWay {
  name: string;
  touch: boolean;
  /** How long after the stroke the person can undo this way, in ms. */
  after: number;
  undo(page: Page, cdp: CDPSession, stage: Stage): Promise<void>;
}

const WAYS: UndoWay[] = [
  {
    name: 'Rückgängig in the bar',
    touch: false,
    after: 0,
    undo: (page) => page.locator('[data-action="edit.undo"]').click(),
  },
  {
    name: 'a two-finger tap',
    touch: true,
    // The engine drops touches for 500 ms after the pen lifted (palm rejection).
    after: 650,
    undo: (_page, cdp, stage) =>
      fingerTap(cdp, stage.x + stage.width * 0.55, stage.y + stage.height * 0.7, 2),
  },
];

for (const way of WAYS) {
  test.describe(`undo with ${way.name}`, () => {
    test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 }, hasTouch: way.touch });

    /** A saved first stroke, then the probe: what the screen and the core look like with it. */
    async function oneStroke(page: Page, cdp: CDPSession) {
      await newCourse(page);
      // Off by default (UX-2FTAP).
      if (way.touch)
        await core(page, 'prefs.set', {
          gestures: { two_finger_undo: true, barrel_erase: true },
        });
      const stage = await stageOf(page);
      const [first, second] = [
        around(stage.left, stage.y + 250),
        around(stage.left, stage.y + 420),
      ];
      const blank = await stillShot(page, second);
      await path(cdp, dash(stage.left, stage.y + 250));
      await expect.poll(() => saved(page)).toEqual([1]);
      // Painted from the tiles, as it stays from now on.
      await page.waitForTimeout(300);
      return {
        stage,
        first,
        second,
        blank,
        inked: await shot(page, first),
        ink: await inkOf(page),
      };
    }

    test('right after a stroke it takes that stroke back, not the one before it', async ({
      page,
    }) => {
      const errors = watchErrors(page);
      const cdp = await page.context().newCDPSession(page);
      const { stage, first, second, blank, inked, ink } = await oneStroke(page, cdp);

      // The disk is slow: the core takes 1.5 s for `ink.add`. The person writes a second stroke
      // and undoes while it is on its way.
      await probe(page, { slow: { 'ink.add': 1500 } });
      await path(cdp, dash(stage.left, stage.y + 420));
      if (way.after > 0) await page.waitForTimeout(way.after);
      await way.undo(page, cdp, stage);
      await page.waitForTimeout(150);
      // The undo waits: the stroke it is meant for is not a step in the core yet.
      expect(await stepsAndSaves(page)).toEqual(['ink.add']);

      await expect.poll(() => count(page, 'edit.undo'), { timeout: 8000 }).toBe(1);
      expect(await stepsAndSaves(page)).toEqual(['ink.add', 'edit.undo']);
      // The core has the first stroke and only it; the screen shows the same.
      await expect.poll(() => inkOf(page)).toEqual(ink);
      await expect
        .poll(async () => (await shot(page, second)).equals(blank), { timeout: 8000 })
        .toBe(true);
      await expect.poll(async () => (await shot(page, first)).equals(inked)).toBe(true);
      // Wiederholen brings the new stroke back.
      await setFaults(page, {});
      await page.locator('[data-action="edit.redo"]').click();
      await expect.poll(() => saved(page)).toEqual([2]);
      await expect.poll(async () => (await shot(page, second)).equals(blank)).toBe(false);
      expect(errors).toEqual([]);
    });

    test('while saving fails it waits, then takes back the new stroke and nothing older', async ({
      page,
    }) => {
      const errors = watchErrors(page);
      const cdp = await page.context().newCDPSession(page);
      const { stage, first, second, blank, inked, ink } = await oneStroke(page, cdp);

      // Saving is down. The person writes a second stroke and undoes it.
      await probe(page, { adds: 'retry' });
      await path(cdp, dash(stage.left, stage.y + 420));
      if (way.after > 0) await page.waitForTimeout(way.after);
      await way.undo(page, cdp, stage);
      // The notice comes once the pen has been up for 2 s; saving has been tried again by then.
      await expect(page.locator('.toast')).toContainText(SAVE_NOTICE);
      expect(await count(page, 'ink.add')).toBeGreaterThanOrEqual(2);
      // Nothing was undone: the first stroke is in the core and on the screen, the second one
      // is still on the screen.
      expect(await count(page, 'edit.undo')).toBe(0);
      expect(await inkOf(page)).toEqual(ink);
      expect((await shot(page, first)).equals(inked)).toBe(true);
      expect((await shot(page, second)).equals(blank)).toBe(false);

      // Saving works again: the stroke is saved, then the undo takes it back.
      await setFaults(page, {});
      await expect.poll(() => count(page, 'edit.undo'), { timeout: 20_000 }).toBe(1);
      expect((await stepsAndSaves(page)).slice(-2)).toEqual(['ink.add', 'edit.undo']);
      await expect.poll(() => inkOf(page)).toEqual(ink);
      await expect
        .poll(async () => (await shot(page, second)).equals(blank), { timeout: 8000 })
        .toBe(true);
      await expect.poll(async () => (await shot(page, first)).equals(inked)).toBe(true);
      await expect(page.locator('.toast')).toHaveCount(0);
      // It was the new stroke that went: Wiederholen brings it back.
      await page.locator('[data-action="edit.redo"]').click();
      await expect.poll(() => saved(page)).toEqual([2]);
      expect(errors).toEqual([]);
    });

    test('pressed three times while saving fails it is one undo, and nothing older goes', async ({
      page,
    }) => {
      test.setTimeout(60_000);
      const errors = watchErrors(page);
      const cdp = await page.context().newCDPSession(page);
      const { stage, first, second, blank, inked } = await oneStroke(page, cdp);
      const third = around(stage.left, stage.y + 590);
      const blankThird = await stillShot(page, third);

      // Saving is down. The person writes a second stroke and undoes it. The stroke stays on
      // the screen, so they try again, and once more.
      await probe(page, { adds: 'retry' });
      await path(cdp, dash(stage.left, stage.y + 420));
      if (way.after > 0) await page.waitForTimeout(way.after);
      for (let i = 0; i < 3; i++) {
        await way.undo(page, cdp, stage);
        await page.waitForTimeout(250);
      }
      // Then they write on.
      await path(cdp, dash(stage.left, stage.y + 590));
      await expect(page.locator('.toast')).toContainText(SAVE_NOTICE);
      expect(await count(page, 'edit.undo')).toBe(0);
      expect(await saved(page)).toEqual([1]);

      // Saving works again: the second stroke is saved, one undo takes it back, and the third
      // stroke is saved after that.
      await setFaults(page, {});
      await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([2]);
      await expect
        .poll(async () => (await stepsAndSaves(page)).slice(-3))
        .toEqual(['ink.add', 'edit.undo', 'ink.add']);
      await page.waitForTimeout(500);
      expect(await count(page, 'edit.undo')).toBe(1);
      expect(await saved(page)).toEqual([2]);
      // The stroke from before is still there, in the core and on the screen, and so is the
      // one written last.
      await expect
        .poll(async () => (await shot(page, second)).equals(blank), { timeout: 8000 })
        .toBe(true);
      expect((await shot(page, first)).equals(inked)).toBe(true);
      expect((await shot(page, third)).equals(blankThird)).toBe(false);
      expect(errors).toEqual([]);
    });

    test('pressed twice while the save is slow it takes back that one stroke', async ({ page }) => {
      const errors = watchErrors(page);
      const cdp = await page.context().newCDPSession(page);
      const { stage, first, second, blank, inked, ink } = await oneStroke(page, cdp);

      await probe(page, { slow: { 'ink.add': 3000 } });
      await path(cdp, dash(stage.left, stage.y + 420));
      if (way.after > 0) await page.waitForTimeout(way.after);
      await way.undo(page, cdp, stage);
      await page.waitForTimeout(250);
      await way.undo(page, cdp, stage);
      // Both presses came while the stroke was on its way.
      expect(await stepsAndSaves(page)).toEqual(['ink.add']);

      await expect.poll(() => count(page, 'edit.undo'), { timeout: 8000 }).toBe(1);
      await expect
        .poll(async () => (await shot(page, second)).equals(blank), { timeout: 8000 })
        .toBe(true);
      await page.waitForTimeout(500);
      expect(await stepsAndSaves(page)).toEqual(['ink.add', 'edit.undo']);
      expect(await inkOf(page)).toEqual(ink);
      expect((await shot(page, first)).equals(inked)).toBe(true);
      expect(errors).toEqual([]);
    });

    if (way.touch) {
      test('a three-finger tap takes the waiting undo back, and the stroke stays', async ({
        page,
      }) => {
        test.setTimeout(60_000);
        const errors = watchErrors(page);
        const cdp = await page.context().newCDPSession(page);
        const { stage, first, second, blank, inked } = await oneStroke(page, cdp);

        // Saving is down. Rückgängig, then Wiederholen: the person wants the stroke after all.
        await probe(page, { adds: 'retry' });
        await path(cdp, dash(stage.left, stage.y + 420));
        await page.waitForTimeout(way.after);
        await way.undo(page, cdp, stage);
        await page.waitForTimeout(250);
        await fingerTap(cdp, stage.x + stage.width * 0.55, stage.y + stage.height * 0.7, 3);
        await expect(page.locator('.toast')).toContainText(SAVE_NOTICE);

        // Saving works again: the stroke is saved, and neither step runs.
        await setFaults(page, {});
        await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([2]);
        await page.waitForTimeout(500);
        expect((await stepsAndSaves(page)).filter((op) => op.startsWith('edit.'))).toEqual([]);
        expect(await saved(page)).toEqual([2]);
        expect((await shot(page, first)).equals(inked)).toBe(true);
        expect((await shot(page, second)).equals(blank)).toBe(false);
        expect(errors).toEqual([]);
      });
    }
  });
}

// ----- review of 14 December 2026: the save path and undo (ui-save-1, 2, 4, 5 and 6) -----

/** Dark pixels (ink) in a part of the screen. */
async function darkPixels(page: Page, clip: Clip): Promise<number> {
  const png = (await shot(page, clip)).toString('base64');
  return page.evaluate(async (b64) => {
    const bitmap = await createImageBitmap(
      await (await fetch(`data:image/png;base64,${b64}`)).blob(),
    );
    const g = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
    if (!g) throw new Error('no 2d context');
    g.drawImage(bitmap, 0, 0);
    const d = g.getImageData(0, 0, bitmap.width, bitmap.height).data;
    let dark = 0;
    for (let i = 0; i < d.length; i += 4) {
      const [r, green, b] = [d[i] ?? 255, d[i + 1] ?? 255, d[i + 2] ?? 255];
      if (0.2126 * r + 0.7152 * green + 0.0722 * b < 90) dark++;
    }
    return dark;
  }, png);
}

/** Dark pixels (ink) in the middle of the stage, clear of the bar and the toast. */
function inkPixels(page: Page, s: Stage): Promise<number> {
  return darkPixels(page, {
    x: s.x + 150,
    y: s.y + 60,
    width: s.width - 300,
    height: s.height - 260,
  });
}

/** Rückgängig from the keyboard, for the time the pen is down. */
const undoUnderPen = (page: Page) => async () => {
  await page.locator('[data-action="edit.undo"]').focus();
  await page.keyboard.press('Enter');
};

test.describe('review of 14 December 2026', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 } });

  // ----- ui-save-1: a step pressed under the pen comes after the stroke of that contact -----

  test('Rückgängig under the pen in a fresh course takes back the stroke being written, never the course', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await probe(page);
    await hold(page, cdp, stage.left, stage.y + 420, 900, undoUnderPen(page));
    await expect.poll(() => count(page, 'edit.undo')).toBe(1);
    await page.waitForTimeout(500);
    expect(await stepsAndSaves(page)).toEqual(['ink.add', 'edit.undo']);
    // The course is there, the lecture is open, and nothing was refused.
    expect((await core<{ courses: unknown[] }>(page, 'library.list')).courses).toHaveLength(1);
    expect(new URL(page.url()).hash).toContain('/lecture/');
    await expect(page.locator('.toast.error')).toHaveCount(0);
    expect(await saved(page)).toEqual([0]);
    expect((await calls(page)).filter((c) => c.down).map((c) => c.op)).toEqual([]);
    expect(await mutations(page)).toEqual([]);
    // Wiederholen brings the stroke back.
    await page.locator('[data-action="edit.redo"]').click();
    await expect.poll(() => saved(page)).toEqual([1]);
    expect(errors).toEqual([]);
  });

  test('Rückgängig under the pen in a fresh lecture takes back the stroke being written, never the lecture', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    let stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await page.locator('[data-action="nav.back"]').click();
    // Vorlesung 1 is from today, so a second one starts from ⋮.
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Neue Vorlesung' }).click();
    await editorReady(page);
    const place = placeOf(page);
    stage = await stageOf(page);
    await probe(page);
    await hold(page, cdp, stage.left, stage.y + 420, 900, undoUnderPen(page));
    await expect.poll(() => count(page, 'edit.undo')).toBe(1);
    await page.waitForTimeout(500);
    expect(await stepsAndSaves(page)).toEqual(['ink.add', 'edit.undo']);
    const course = await core<{ sections: { id: string }[] }>(page, 'course.get', {
      course: place.course,
    });
    expect(course.sections.map((s) => s.id)).toContain(place.section);
    expect(placeOf(page)).toEqual(place);
    await expect(page.locator('.toast.error')).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  test('Rückgängig under the pen takes back the stroke being written, not the one before it, and Wiederholen brings it back', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    const older = await inkOf(page);
    await probe(page);
    await hold(page, cdp, stage.left, stage.y + 420, 900, undoUnderPen(page));
    await expect.poll(() => count(page, 'edit.undo')).toBe(1);
    await page.waitForTimeout(500);
    expect(await stepsAndSaves(page)).toEqual(['ink.add', 'edit.undo']);
    expect(await inkOf(page)).toEqual(older);
    await page.locator('[data-action="edit.redo"]').click();
    await expect.poll(() => saved(page)).toEqual([2]);
    expect(errors).toEqual([]);
  });

  // ----- ui-save-2: a page that comes back from the trash shows its ink -----

  test('a page that Rückgängig brings back from the trash shows its ink', async ({ page }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await page.mouse.move(stage.left, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await page.waitForTimeout(700);
    expect(await inkPixels(page, stage)).toBe(0);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1, 1]);
    await expect.poll(() => inkPixels(page, stage)).toBeGreaterThan(100);
    await trashPageTwo(page);
    await page.locator('.toast').getByRole('button', { name: 'Rückgängig' }).click();
    await expect.poll(() => saved(page)).toEqual([1, 1]);
    // Page 2 at the same place in the window as when it was written.
    await page.mouse.move(stage.left, stage.y + 300);
    await page.mouse.wheel(0, -stage.width * 5);
    await page.mouse.wheel(0, stage.width * 1.45);
    await expect.poll(() => inkPixels(page, stage), { timeout: 5000 }).toBeGreaterThan(100);
    expect(errors).toEqual([]);
  });

  // ----- ui-save-4: a stroke saved after its editor closed shows in the editor that is open -----

  test('a stroke that waited for its save is on the page of the lecture that was opened again', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect(page.locator('.toast')).toContainText(SAVE_NOTICE);
    await page.locator('[data-action="nav.back"]').click();
    await page.getByRole('link', { name: /Vorlesung 1/ }).click();
    await editorReady(page);
    // Saving works again: the queue of the editor that closed saves the stroke.
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1]);
    await expect.poll(() => inkPixels(page, stage), { timeout: 5000 }).toBeGreaterThan(100);
    expect(errors).toEqual([]);
  });

  // ----- ui-save-5: the notice that saving fails comes back while strokes queue unsaved -----

  test('while saving still fails the person is told again after the notice was closed', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 250));
    const toast = page.locator('.toast');
    await expect(toast).toContainText(SAVE_NOTICE);
    await toast.getByRole('button', { name: 'Schließen' }).click();
    await expect(toast).toHaveCount(0);
    await path(cdp, dash(stage.left, stage.y + 300));
    await path(cdp, dash(stage.left, stage.y + 350));
    expect(await saved(page)).toEqual([0]);
    // Three strokes are unsaved and the tries go on: the notice says so again.
    await expect(toast).toContainText(SAVE_NOTICE, { timeout: 8000 });
    // Saving works again: everything is saved and the notice goes.
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([3]);
    await expect(toast).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  // ----- ui-save-6: a stroke refused for good leaves the screen and is not called safe -----

  test('a refused stroke on the empty page after the last one leaves the screen, and its notice does not call it safe', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await page.mouse.move(stage.left, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await page.waitForTimeout(700);
    await probe(page, { firstAdd: 'refuse' });
    await path(cdp, dash(stage.left, stage.y + 250));
    const toast = page.locator('.toast');
    await expect(toast).toBeVisible({ timeout: 5000 });
    expect(await saved(page)).toEqual([1]);
    await expect(toast).toContainText('Die letzte Änderung ließ sich nicht speichern');
    await expect(toast).not.toContainText('sicher');
    await expect.poll(() => inkPixels(page, stage), { timeout: 5000 }).toBe(0);
    // The next stroke there is saved and stays.
    await path(cdp, dash(stage.left, stage.y + 300));
    await expect.poll(() => saved(page)).toEqual([1, 1]);
    await expect.poll(() => inkPixels(page, stage)).toBeGreaterThan(100);
    expect(errors).toEqual([]);
  });

  // The recheck of ui-save-6: the stroke written right after the refused one makes the page and
  // is saved before the core's "no such page" for the refused one is applied. It was wiped from
  // the screen with the refused one, saved but not to be seen until the lecture was opened again.

  /** The empty page after page 1 at the top of the view, and where three strokes go on it. */
  async function emptySecondPage(
    page: Page,
    cdp: CDPSession,
  ): Promise<Record<'a' | 'b' | 'c', Clip> & Stage> {
    await newCourse(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await page.mouse.move(stage.left, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await page.waitForTimeout(700);
    expect(await inkPixels(page, stage)).toBe(0);
    return {
      ...stage,
      a: around(stage.left, stage.y + 250),
      b: around(stage.left, stage.y + 350),
      c: around(stage.left, stage.y + 450),
    };
  }

  test('the stroke after a refused one, saved while the refused one is read back, stays on the screen', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    const at = await emptySecondPage(page, cdp);
    // The first stroke on the empty page is refused. The read that follows is answered late,
    // with the core as it was at the call: no such page.
    await probe(page, { firstAdd: 'refuse', late: { 'ink.page': 2500 } });
    await path(cdp, dash(at.left, at.y + 250));
    // The person writes on: this stroke makes the page and is saved.
    await path(cdp, dash(at.left, at.y + 350));
    await expect.poll(() => saved(page)).toEqual([1, 1]);
    expect(await count(page, 'ink.page')).toBe(1);
    // The read is still on its way: both strokes are on the screen as written.
    expect(await darkPixels(page, at.a)).toBeGreaterThan(20);
    expect(await darkPixels(page, at.b)).toBeGreaterThan(20);
    // The late answer takes the refused stroke away, and only that one.
    await expect.poll(() => darkPixels(page, at.a), { timeout: 8000 }).toBe(0);
    expect(await darkPixels(page, at.b)).toBeGreaterThan(20);
    await expect(page.locator('.toast')).toContainText(
      'Die letzte Änderung ließ sich nicht speichern',
    );
    // A third stroke on that page is saved and stays with the second.
    await path(cdp, dash(at.left, at.y + 450));
    await expect.poll(() => saved(page)).toEqual([1, 2]);
    await page.waitForTimeout(300);
    expect(await darkPixels(page, at.a)).toBe(0);
    expect(await darkPixels(page, at.b)).toBeGreaterThan(20);
    expect(await darkPixels(page, at.c)).toBeGreaterThan(20);
    expect(errors).toEqual([]);
  });

  test('the stroke after a refused one, saved under the pen of a third, stays on the screen at the lift', async ({
    page,
  }) => {
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    const at = await emptySecondPage(page, cdp);
    const NO_PAGE_MS = 1500;
    // The first stroke is refused; "no such page" for it arrives after 1.5 s, the answer to the
    // save of the second stroke after 2.5 s: both while the pen is down for the third.
    await probe(page, { firstAdd: 'refuse', late: { 'ink.page': NO_PAGE_MS, 'ink.add': 2500 } });
    const start = Date.now();
    await path(cdp, dash(at.left, at.y + 250));
    await path(cdp, dash(at.left, at.y + 350));
    await hold(page, cdp, at.left, at.y + 450, 3500, async () => {
      // The pen is down before the first of the two answers: else this is the test above.
      expect(Date.now() - start).toBeLessThan(NO_PAGE_MS);
    });
    // At the lift the refused stroke goes. The second is saved and stays, and so does the third.
    await expect.poll(() => darkPixels(page, at.a), { timeout: 5000 }).toBe(0);
    expect(await darkPixels(page, at.b)).toBeGreaterThan(20);
    expect(await darkPixels(page, at.c)).toBeGreaterThan(20);
    await expect.poll(() => saved(page), { timeout: 10_000 }).toEqual([1, 2]);
    await page.waitForTimeout(300);
    expect(await darkPixels(page, at.a)).toBe(0);
    expect(await darkPixels(page, at.b)).toBeGreaterThan(20);
    expect(await darkPixels(page, at.c)).toBeGreaterThan(20);
    // Nothing reached the core or the DOM while the pen was down.
    expect((await calls(page)).filter((c) => c.down)).toEqual([]);
    expect(await mutations(page)).toEqual([]);
    expect(errors).toEqual([]);
  });
});

// ----- #18: a lecture opened again while a save fails shows the strokes that still wait -----

// Bug hunt finding states-2 of 14 December 2026: the new editor read the page from the core,
// which does not have a stroke that still waits in the queue of the editor that closed. The
// stroke was gone from the page while the notice promised that the ink stays visible.
test.describe('a lecture opened again while saving fails', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 } });

  /** Zurück to the course. */
  async function leave(page: Page): Promise<{ course: string; section: string }> {
    const place = placeOf(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.getByRole('heading', { level: 1, name: 'Analysis' })).toBeVisible();
    return place;
  }

  async function open(page: Page, place: { course: string; section: string }): Promise<void> {
    await page.evaluate(
      ({ course, section }) => (location.hash = `#/course/${course}/lecture/${section}`),
      place,
    );
    await editorReady(page);
    // Every page is read: what the core does not have would be gone by now.
    await page.waitForTimeout(400);
  }

  const leaveAndOpen = async (page: Page) => open(page, await leave(page));

  /** Scrolls the foot of page 1 off: the empty page after it is on screen. */
  async function toPageTwo(page: Page, stage: Stage): Promise<void> {
    await page.mouse.move(stage.left, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await page.waitForTimeout(700);
  }

  /** A lecture whose newest stroke waits: saving is down. */
  async function waiting(page: Page) {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    const at = (y: number) => around(stage.left, stage.y + y);
    const write = (y: number) => path(cdp, dash(stage.left, stage.y + y));
    await probe(page, { adds: 'retry' });
    await write(250);
    const toast = page.locator('.toast');
    await expect(toast).toContainText(SAVE_NOTICE);
    return { cdp, stage, at, write, toast, errors };
  }

  test('the stroke is on the page, once, and what is written there comes after it', async ({
    page,
  }) => {
    const { at, write, toast, errors } = await waiting(page);
    const shown = await darkPixels(page, at(250));
    expect(shown).toBeGreaterThan(20);
    await leaveAndOpen(page);
    expect(await saved(page)).toEqual([0]);
    await expect(toast).toContainText(SAVE_NOTICE);
    expect(await darkPixels(page, at(250)), 'the waiting stroke is gone from the page').toBe(shown);

    // The person closed the notice and writes on: this stroke waits as well, and they hear it.
    await toast.getByRole('button', { name: 'Schließen' }).click();
    await expect(toast).toHaveCount(0);
    await write(350);
    await expect(toast).toContainText(SAVE_NOTICE, { timeout: 8000 });
    // Both are there after another round, too.
    await leaveAndOpen(page);
    expect(await darkPixels(page, at(250))).toBe(shown);
    expect(await darkPixels(page, at(350))).toBeGreaterThan(20);

    // Saving works again: two strokes, in the order they were written, each on the page once.
    const before = await shot(page, at(250));
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([2]);
    await expect(toast).toHaveCount(0);
    await page.waitForTimeout(500);
    expect((await shot(page, at(250))).equals(before)).toBe(true);
    expect(await darkPixels(page, at(350))).toBeGreaterThan(20);
    // The newest step is the stroke written last.
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(() => saved(page)).toEqual([1]);
    await expect.poll(() => darkPixels(page, at(350))).toBe(0);
    expect(await darkPixels(page, at(250))).toBe(shown);
    expect(errors).toEqual([]);
  });

  test('a stroke on a page the core does not have yet is on that page, and so is the next one', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    const at = (y: number) => around(stage.left, stage.y + y);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    await toPageTwo(page, stage);
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 350));
    await expect(page.locator('.toast')).toContainText(SAVE_NOTICE);

    await leaveAndOpen(page);
    // Page 1 has its own stroke and not the one of page 2.
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    expect(await darkPixels(page, at(350))).toBe(0);
    await toPageTwo(page, stage);
    expect(await darkPixels(page, at(350)), 'page 2 lost its stroke').toBeGreaterThan(20);
    await path(cdp, dash(stage.left, stage.y + 450));

    // Saving works again: one new page with both strokes.
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1, 2]);
    await page.waitForTimeout(500);
    expect(await darkPixels(page, at(350))).toBeGreaterThan(20);
    expect(await darkPixels(page, at(450))).toBeGreaterThan(20);
    expect(await saved(page)).toEqual([1, 2]);
    expect(errors).toEqual([]);
  });

  test('erased in the new editor, the stroke stays away once saving works', async ({ page }) => {
    const { cdp, stage, at, errors } = await waiting(page);
    await leaveAndOpen(page);
    await page.locator('[data-action="tool.eraser"]').click();
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => darkPixels(page, at(250))).toBe(0);
    await page.waitForTimeout(700);
    // The core does not have the stroke yet: the eraser waits behind it, or it comes back.
    expect(await count(page, 'ink.erase')).toBe(0);
    await setFaults(page, {});
    await expect.poll(() => count(page, 'ink.erase'), { timeout: 20_000 }).toBe(1);
    await page.waitForTimeout(500);
    expect(await saved(page)).toEqual([0]);
    expect(await darkPixels(page, at(250))).toBe(0);
    expect(errors).toEqual([]);
  });

  test('Rückgängig in the new editor takes the waiting stroke back once saving works', async ({
    page,
  }) => {
    const { at, errors } = await waiting(page);
    await leaveAndOpen(page);
    await page.locator('[data-action="edit.undo"]').click();
    await page.waitForTimeout(500);
    expect(await count(page, 'edit.undo')).toBe(0);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    await setFaults(page, {});
    await expect.poll(() => count(page, 'edit.undo'), { timeout: 20_000 }).toBe(1);
    await expect.poll(() => darkPixels(page, at(250))).toBe(0);
    await page.waitForTimeout(500);
    expect(await darkPixels(page, at(250))).toBe(0);
    expect(await saved(page)).toEqual([0]);
    expect(errors).toEqual([]);
  });

  test('another lecture of the course shows its own ink only', async ({ page }) => {
    const { stage, at, write, errors } = await waiting(page);
    const first = await leave(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Neue Vorlesung' }).click();
    await expect.poll(() => placeOf(page).section).not.toBe(first.section);
    await editorReady(page);
    await page.waitForTimeout(400);
    expect(await inkPixels(page, stage)).toBe(0);
    await write(350);
    const second = placeOf(page);

    await leave(page);
    await open(page, first);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    expect(await darkPixels(page, at(350))).toBe(0);
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1]);
    await leave(page);
    await open(page, second);
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1]);
    expect(await darkPixels(page, at(250))).toBe(0);
    expect(await darkPixels(page, at(350))).toBeGreaterThan(20);
    expect(errors).toEqual([]);
  });

  test('the course went to the trash and came back meanwhile: the stroke is there', async ({
    page,
  }) => {
    const { at, errors } = await waiting(page);
    const place = await leave(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Kurs in den Papierkorb' }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Kurse');
    // Restored in the Papierkorb of another window.
    await page.evaluate(async (course) => {
      const mock = (
        globalThis as unknown as {
          paigaresMock: { call: (op: string, args: object) => Promise<unknown> };
        }
      ).paigaresMock;
      const { session } = (await mock.call('session.open', {})) as { session: string };
      await mock.call('trash.restore', { session, target: { kind: 'course', course } });
    }, place.course);
    await open(page, place);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1]);
    await page.waitForTimeout(500);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    expect(errors).toEqual([]);
  });

  test('refused for good at last, the stroke leaves the page of the new editor', async ({
    page,
  }) => {
    test.setTimeout(60_000);
    const errors = watchErrors(page);
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await stageOf(page);
    const at = (y: number) => around(stage.left, stage.y + y);
    await path(cdp, dash(stage.left, stage.y + 250));
    await expect.poll(() => saved(page)).toEqual([1]);
    // One stroke waits on page 1, one on the empty page after it.
    await probe(page, { adds: 'retry' });
    await path(cdp, dash(stage.left, stage.y + 350));
    await toPageTwo(page, stage);
    await path(cdp, dash(stage.left, stage.y + 450));
    await leaveAndOpen(page);
    expect(await darkPixels(page, at(350))).toBeGreaterThan(20);
    await setFaults(page, { refuse: ['ink.add'] });
    await expect(page.locator('.toast')).toContainText(
      'Die letzte Änderung ließ sich nicht speichern',
      { timeout: 20_000 },
    );
    await expect.poll(() => darkPixels(page, at(350))).toBe(0);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    await toPageTwo(page, stage);
    await expect.poll(() => darkPixels(page, at(450))).toBe(0);
    expect(errors).toEqual([]);
  });

  test('Erneut versuchen after a failed opening shows the stroke as well', async ({ page }) => {
    const { at, errors } = await waiting(page);
    const place = await leave(page);
    await setFaults(page, { adds: 'retry', refuse: ['ink.page'] });
    await page.evaluate(
      ({ course, section }) => (location.hash = `#/course/${course}/lecture/${section}`),
      place,
    );
    const again = page.getByRole('button', { name: 'Erneut versuchen' });
    await expect(again).toBeVisible();
    await setFaults(page, { adds: 'retry' });
    await again.click();
    await editorReady(page);
    await page.waitForTimeout(400);
    expect(await darkPixels(page, at(250))).toBeGreaterThan(20);
    await setFaults(page, {});
    await expect.poll(() => saved(page), { timeout: 20_000 }).toEqual([1]);
    expect(errors).toEqual([]);
  });
});
