// Demo data for the MockBackend: plausible courses from the owner's modules (plan, Fachprofil
// table) in German or English, with lectures, a little ink and something in the trash. Used by
// UI development (`?mock=demo`) and browser e2e; it never reaches the core.

import { MockBackend, type MockOptions } from './mock';
import { encodeSyntheticStroke, type SyntheticStroke } from './stroke';

/** The UI language of the demo data. */
export type DemoLanguage = 'de' | 'en';

const WEEK_MS = 7 * 86_400_000;

/** Course names from the plan's Fachprofil table, in both languages. */
export const DEMO_COURSES: Readonly<Record<DemoLanguage, readonly string[]>> = {
  de: [
    'Theoretische Informatik',
    'Programmieren',
    'Lineare Algebra',
    'Digitaltechnik',
    'Webengineering',
    'Projektmanagement',
    'Interkulturelle Kommunikation',
  ],
  en: [
    'Theoretical Computer Science',
    'Programming',
    'Linear Algebra',
    'Digital Logic',
    'Web Engineering',
    'Project Management',
    'Intercultural Communication',
  ],
};

/** Lectures per course, in the order of {@link DEMO_COURSES}. */
const LECTURES = [8, 7, 6, 5, 3, 2, 1] as const;

function circle(cx: number, cy: number, r: number, n = 48): [number, number][] {
  return Array.from({ length: n + 1 }, (_, i) => {
    const a = (i / n) * 2 * Math.PI;
    return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
  });
}

function line(x0: number, y0: number, x1: number, y1: number, n = 12): [number, number][] {
  return Array.from({ length: n + 1 }, (_, i) => [
    x0 + ((x1 - x0) * i) / n,
    y0 + ((y1 - y0) * i) / n,
  ]);
}

/** A small automaton sketch: a heading line, a highlighter mark, two states and an arrow. */
function demoInk(t0: number): Uint8Array[] {
  const pen = (points: [number, number][], extra: Partial<SyntheticStroke> = {}) =>
    encodeSyntheticStroke({
      tool: 'fountain',
      colour: 0,
      width: 240,
      t0,
      dur: 400,
      points,
      ...extra,
    });
  return [
    pen(line(100, 150, 420, 152, 24)),
    pen(line(100, 140, 380, 140, 8), { tool: 'highlighter', colour: 16, width: 2400 }),
    pen(circle(300, 320, 40)),
    pen(circle(520, 320, 40)),
    pen(circle(520, 320, 32), { colour: 1 }),
    pen(line(342, 320, 476, 320)),
    pen([
      [462, 308],
      [478, 320],
      [462, 332],
    ]),
  ];
}

/**
 * A MockBackend with the demo data: seven courses with their lectures (the newest course first in
 * the library), ink on the first page of the newest lecture of the first course, and one lecture
 * of the second course in the trash.
 */
export function demoBackend(language: DemoLanguage, options: MockOptions = {}): MockBackend {
  const mock = new MockBackend(options);
  const now = (options.now ?? Date.now)();
  const names = DEMO_COURSES[language];
  names.forEach((title, i) => {
    const lectures = LECTURES[i] ?? 1;
    const start = now - (lectures + 1) * WEEK_MS - i * 3_600_000;
    const course = mock.seedCourse({ title, created_at: start });
    for (let n = 1; n <= lectures; n++) {
      const at = start + n * WEEK_MS - i * 60_000;
      const { page } = mock.seedLecture(course, n, at);
      if (i === 0 && n === lectures) mock.seedInk(page, demoInk(at));
    }
    if (i === 1) mock.seedLecture(course, lectures + 1, now - 86_400_000, now - 3_600_000);
  });
  return mock;
}
