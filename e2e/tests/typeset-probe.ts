// Helpers for the Reinschrift panel and the export specs against the MockBackend: open the
// demo's lecture to check (Theoretische Informatik, Vorlesung 8: seven uncertain readings,
// three of them the same wrong one; docs/api/test3.md §6), open the panel, find blocks.

import { expect, type Page } from '@playwright/test';
import { core, editorReady, mockOf } from './editor-probe';

export interface Lecture {
  course: string;
  section: string;
}

/** Opens the newest lecture of the demo's first course, the one with readings to check. */
export async function openLectureToCheck(page: Page, query = 'mock=demo'): Promise<Lecture> {
  await page.goto(`/?${query}`);
  await page.waitForFunction((name) => name in globalThis, mockOf);
  const { courses } = await core<{ courses: { id: string }[] }>(page, 'library.list');
  const course = courses[0]?.id ?? '';
  const { sections } = await core<{ sections: { id: string; number: number }[] }>(
    page,
    'course.get',
    { course },
  );
  const newest = sections.reduce((a, b) => (a.number > b.number ? a : b));
  await page.evaluate((hash) => (location.hash = hash), `#/course/${course}/lecture/${newest.id}`);
  await editorReady(page);
  return { course, section: newest.id };
}

/** The panel, as a screen reader finds it: the region named "Reinschrift". */
export const panelOf = (page: Page) => page.getByRole('region', { name: 'Reinschrift' });

/** Opens the panel with V from the page and waits for its document. */
export async function openPanel(page: Page): Promise<void> {
  await page
    .locator('.stage')
    .focus()
    .catch(() => {});
  await page.keyboard.press('v');
  await expect(panelOf(page).locator('button[data-block]').first()).toBeVisible();
}

/** The blocks of the lecture as the core has them now. */
export async function blocksOf(
  page: Page,
  lecture: Lecture,
): Promise<
  {
    key: string;
    page: string;
    status: string;
    strokes: string[];
    continues?: boolean;
    content: { kind: string; tex?: string };
    origin?: { corrected: boolean };
  }[]
> {
  const doc = await core<{ blocks: never[] }>(page, 'typeset.get', lecture);
  return doc.blocks;
}

/** How many readings are left to check, as the core counts them. */
export async function toCheckOf(page: Page, lecture: Lecture): Promise<number> {
  return (await blocksOf(page, lecture)).filter((b) =>
    ['uncertain', 'parse_error', 'stale'].includes(b.status),
  ).length;
}
