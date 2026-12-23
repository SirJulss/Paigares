// Where a lecture opens (docs/screens/course.md, "Interaction"): the tiles of the Kurs screen and
// Weiterschreiben go to the same page.

import type { DocId, PageSummary, Position, SectionSummary } from '@paigares/api';

/**
 * The page the lecture was left on: the one `position.last` names when it is in this lecture,
 * else the last page with ink, else the first page. The contract has no position per lecture.
 */
export function lastPlace(
  lecture: SectionSummary,
  pages: readonly PageSummary[] | undefined,
  position: Position | undefined,
): DocId | undefined {
  if (position?.section === lecture.id) return position.page;
  const written = pages?.filter((p) => p.strokes > 0).at(-1);
  return written?.id ?? lecture.first_page ?? undefined;
}

/** Whether `at` lies on the same day as `now`, on this device's clock. */
export function sameDay(at: number, now: number): boolean {
  const [a, b] = [new Date(at), new Date(now)];
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}
