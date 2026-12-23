import type { PageSummary, Position, SectionSummary } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { lastPlace, sameDay } from './last-place';

const lecture = { id: 'S', first_page: 'P1' } as SectionSummary;
const pages = [
  { id: 'P1', strokes: 4 },
  { id: 'P2', strokes: 9 },
  { id: 'P3', strokes: 0 },
] as PageSummary[];

describe('where a lecture opens', () => {
  it('is the last position when it lies in this lecture', () => {
    expect(lastPlace(lecture, pages, { section: 'S', page: 'P1' } as Position)).toBe('P1');
  });

  it('else the last page with ink, else the first page', () => {
    const other = { section: 'T', page: 'X' } as Position;
    expect(lastPlace(lecture, pages, other)).toBe('P2');
    expect(lastPlace(lecture, pages.slice(2), undefined)).toBe('P1');
    expect(lastPlace(lecture, undefined, undefined)).toBe('P1');
  });
});

describe('the same day', () => {
  it('goes by this device’s calendar, not by 24 hours', () => {
    const at = (day: number, hour: number, minute = 0) =>
      new Date(2026, 11, day, hour, minute).getTime();
    expect(sameDay(at(14, 0), at(14, 23, 59))).toBe(true);
    expect(sameDay(at(14, 23, 40), at(15, 0, 10))).toBe(false);
    expect(sameDay(at(14, 10), new Date(2027, 11, 14, 10).getTime())).toBe(false);
  });
});
