// Demo data for the MockBackend: plausible courses from the owner's modules (plan, Fachprofil
// table) in German or English, with lectures, pages of synthetic ink and something in the trash
// (docs/screens/course.md, appendix "Demo data"). Used by UI development (`?mock=demo`), browser
// e2e and the beauty shots; it never reaches the core.
//
// The ink is synthetic and deterministic: a seeded PRNG (mulberry32) draws handwriting-like
// words, formulas, automata, tables and highlighter bands as stroke-format v1 strokes. It is
// never real handwriting. The same seed gives the same bytes on every run, so screenshots are
// stable. Pages beyond the first come into being the way the contract makes them, with their
// first ink (`ink.add` with `new_page`), in a seeding session that is closed afterwards; the
// backend answers other calls only once the seeding is done.

import type { Req, Res } from './backend';
import type { OpName } from './generated/api';
import type { ApiEvent, DocId, SectionId, Topic } from './model';
import { MockBackend, type MockOptions } from './mock';
import { encodeSyntheticStroke, type SyntheticStroke } from './stroke';
import { encodeInkBatch } from './wire';

/** The UI language of the demo data. */
export type DemoLanguage = 'de' | 'en';

const HOUR_MS = 3_600_000;
const DAY_MS = 24 * HOUR_MS;
const WEEK_MS = 7 * DAY_MS;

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

// ---------------------------------------------------------------------------------------------
// The plan of the demo (docs/screens/course.md, appendix)
// ---------------------------------------------------------------------------------------------

type Block = 'automaton' | 'table' | 'formula' | 'definition' | 'band';

/** One page: how far it is written (0 = no ink, 1 = full) and blocks that come first. */
interface PagePlan {
  fill: number;
  first?: readonly Block[];
}

interface LecturePlan {
  /** Local date and time as [year, month 1-12, day, hour, minute]. */
  at: readonly [number, number, number, number, number];
  pages: readonly PagePlan[];
}

interface CoursePlan {
  lectures: readonly LecturePlan[];
}

/**
 * The demo's one item in the trash: Vorlesung 8 of Programmieren, so Programmieren keeps 14
 * lectures (1 to 7 and 9 to 15) and the Papierkorb shows "Vorlesung 8" as its specs and tests do.
 */
const TRASHED = { course: 1, lecture: 8 } as const;

const FULL: PagePlan = { fill: 1 };
const page = (fill: number, ...first: Block[]): PagePlan => ({ fill, first });

/** Weekly lectures from a first date, `count` of them, each with the pages `pages(n)` gives. */
function weekly(
  first: readonly [number, number, number],
  hour: readonly [number, number],
  count: number,
  pages: (n: number) => readonly PagePlan[],
): LecturePlan[] {
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(first[0], first[1] - 1, first[2] + 7 * i);
    return {
      at: [d.getFullYear(), d.getMonth() + 1, d.getDate(), hour[0], hour[1]] as const,
      pages: pages(i + 1),
    };
  });
}

/** Theoretische Informatik: 8 lectures, 24 pages, 23 with ink (the Kurs screen's ready state). */
const THEORY: Record<number, readonly PagePlan[]> = {
  8: [
    page(1, 'automaton', 'table'),
    page(1, 'formula', 'band'),
    page(0.45, 'table', 'definition', 'formula'),
  ],
  7: [page(1, 'formula', 'table', 'automaton'), FULL, FULL, FULL, FULL],
  6: [page(1, 'automaton'), FULL, FULL, FULL],
  5: [FULL, FULL, FULL, FULL, FULL, FULL],
  4: [FULL, page(0.6)],
  3: [page(0)],
  2: [page(0.7)],
  1: [FULL, page(0.3)],
};

const PLANS: readonly CoursePlan[] = [
  { lectures: weekly([2026, 10, 18], [8, 15], 8, (n) => THEORY[n] ?? [FULL]) },
  {
    lectures: weekly([2026, 8, 31], [10, 0], 15, (n) => [
      n % 3 === 0 ? page(0.4, 'table') : page(0.4),
      ...(n === 15 ? [page(0.3)] : []),
    ]),
  },
  { lectures: weekly([2026, 11, 3], [9, 45], 6, () => [page(0.5, 'formula')]) },
  {
    lectures: weekly([2026, 11, 11], [13, 30], 5, (n) => [
      n === 5 ? page(0.4, 'automaton') : page(0.4),
    ]),
  },
  { lectures: weekly([2026, 11, 26], [11, 30], 3, () => [page(0.3)]) },
  { lectures: weekly([2026, 11, 30], [14, 0], 2, () => [page(0.3)]) },
  { lectures: weekly([2026, 12, 9], [8, 0], 1, () => [page(0)]) },
];

/** The demo's "today": the dates above are as the specs show them when `now` is this moment. */
const ANCHOR = (): number => new Date(2026, 11, 13, 9, 0).getTime();

// ---------------------------------------------------------------------------------------------
// Synthetic handwriting (ported from the course-grid prototype, `drawPage`)
// ---------------------------------------------------------------------------------------------

/** Page units per mm: the page is 1000 units wide, A4 is 210 mm. */
const K = 1000 / 210;

type Pt = readonly [number, number];

/** mulberry32. */
function rng(seed: number): () => number {
  let s = seed | 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

interface Style {
  tool?: SyntheticStroke['tool'];
  colour: number;
  width: number;
}

const INK: Style = { colour: 0, width: 240 };
const BLUE: Style = { colour: 1, width: 240 };
const RED: Style = { colour: 2, width: 240 };
const GREY: Style = { colour: 7, width: 200 };
const LABEL: Style = { colour: 1, width: 200 };
const RULE: Style = { colour: 0, width: 200 };
const HEAD: Style = { colour: 1, width: 300 };
const DOT: Style = { colour: 0, width: 340 };
const BAND: Style = { tool: 'highlighter', colour: 16, width: 2500 };

/** Collects strokes in mm; every `move` starts a new stroke, as one pen-down. */
class Pen {
  readonly strokes: Uint8Array[] = [];
  #points: Pt[] = [];
  #style: Style = INK;
  #t: number;

  constructor(t0: number) {
    this.#t = t0;
  }

  begin(style: Style, x: number, y: number): this {
    this.end();
    this.#style = style;
    this.#points = [[x, y]];
    return this;
  }

  line(x: number, y: number): this {
    this.#points.push([x, y]);
    return this;
  }

  quad(cx: number, cy: number, x: number, y: number, n = 4): this {
    const [x0, y0] = this.#points.at(-1) ?? [x, y];
    for (let i = 1; i <= n; i++) {
      const t = i / n;
      const u = 1 - t;
      this.#points.push([
        u * u * x0 + 2 * u * t * cx + t * t * x,
        u * u * y0 + 2 * u * t * cy + t * t * y,
      ]);
    }
    return this;
  }

  cubic(c1x: number, c1y: number, c2x: number, c2y: number, x: number, y: number, n = 10): this {
    const [x0, y0] = this.#points.at(-1) ?? [x, y];
    for (let i = 1; i <= n; i++) {
      const t = i / n;
      const u = 1 - t;
      const a = u * u * u;
      const b = 3 * u * u * t;
      const c = 3 * u * t * t;
      const d = t * t * t;
      this.#points.push([a * x0 + b * c1x + c * c2x + d * x, a * y0 + b * c1y + c * c2y + d * y]);
    }
    return this;
  }

  end(): void {
    if (this.#points.length === 0) return;
    const points = this.#points.map(([x, y]) => [x * K, y * K] as const);
    const dur = 120 + points.length * 12;
    this.strokes.push(
      encodeSyntheticStroke({
        tool: this.#style.tool ?? 'fountain',
        colour: this.#style.colour,
        width: this.#style.width,
        t0: this.#t,
        dur,
        points,
      }),
    );
    this.#t += dur + 180;
    this.#points = [];
  }
}

/** The strokes of one page, top to bottom; the highlighter band comes before its text. */
function drawPage(seed: number, number: number, plan: PagePlan, t0: number): Uint8Array[] {
  if (plan.fill <= 0) return [];
  const R = rng(seed);
  const pen = new Pen(t0);
  const L = 16;
  const RM = 196;
  const limit = 18 + (280 - 18) * plan.fill;

  /** A cursive-looking word: humps of x-height, ascenders, descender loops, slanted. */
  const word = (x: number, y: number, len: number, xh: number, style: Style = INK): number => {
    let cx = x;
    pen.begin(style, cx, y);
    const slant = 0.22;
    for (let i = 0; i < len; i++) {
      const t = R();
      const lw = xh * (0.85 + R() * 0.45);
      let h = xh * (0.8 + R() * 0.2);
      if (t < 0.18) h = xh * 2.1;
      const top = y - h;
      const mid = cx + lw * 0.5;
      pen.quad(cx + slant * h * 0.3, top, mid + slant * h, top, 3);
      if (t > 0.88) {
        pen.quad(mid + lw * 0.3, y + xh * 1.3, mid - lw * 0.1, y + xh * 1.1, 3);
        pen.quad(mid, y + xh * 0.2, cx + lw, y, 3);
      } else {
        pen.quad(cx + lw * 0.7, y + xh * 0.05, cx + lw, y - xh * 0.1 * R(), 3);
      }
      cx += lw;
    }
    pen.end();
    return cx;
  };
  const textLine = (x: number, y: number, maxX: number, xh = 2.6, style: Style = INK): number => {
    let cx = x;
    while (cx < maxX - 8) {
      const len = 2 + Math.floor(R() * 5);
      if (cx + len * xh * 1.05 > maxX) break;
      cx = word(cx, y, len, xh, style) + xh * (1.4 + R() * 1.0);
    }
    return cx;
  };
  const band = (x: number, y: number, w: number) => {
    pen
      .begin(BAND, x, y)
      .line(x + w, y + 0.1)
      .end();
  };
  const arrowHead = (x: number, y: number, ang: number) => {
    pen
      .begin(INK, x - 2.2 * Math.cos(ang - 0.45), y - 2.2 * Math.sin(ang - 0.45))
      .line(x, y)
      .line(x - 2.2 * Math.cos(ang + 0.45), y - 2.2 * Math.sin(ang + 0.45))
      .end();
  };
  const circle = (x: number, y: number, r: number) => {
    const a0 = R() * 6;
    let first = true;
    for (let a = 0; a <= Math.PI * 2 + 0.35; a += 0.2) {
      const rr = r * (1 + 0.04 * Math.sin(a * 3 + a0));
      const px = x + rr * Math.cos(a + a0);
      const py = y + rr * Math.sin(a + a0);
      if (first) pen.begin(INK, px, py);
      else pen.line(px, py);
      first = false;
    }
    pen.end();
  };

  let y = 20;
  if (number === 1) {
    // A heading in blue, underlined, with a short grey date at the right.
    const end = word(L, y + 4, 4, 3.6, HEAD);
    word(end + 4, y + 4, 7, 3.6, HEAD);
    pen
      .begin(BLUE, L, y + 7)
      .quad(L + 45, y + 7.6, end + 40, y + 6.8, 8)
      .end();
    word(166, y + 3, 6, 2, GREY);
    y += 18;
  }

  const blocks = {
    definition: () => {
      word(L, y, 4, 2.6, RED);
      textLine(L + 18, y, RM);
      y += 10;
      textLine(L + 6, y, RM - 30 * R());
      y += 12;
    },
    paragraph: (highlight: boolean) => {
      const lines = 2 + Math.floor(R() * 3);
      const marked = highlight ? 0 : R() < 0.3 ? Math.floor(R() * lines) : -1;
      for (let k = 0; k < lines && y < limit; k++) {
        const end = k === lines - 1 ? RM - 40 * R() : RM;
        if (k === marked) band(L - 1, y - 1.4, Math.min(end, RM) - L - 10 * R());
        textLine(L + (k === 0 ? 5 : 0), y, end);
        y += 10;
      }
      y += 8;
    },
    formula: () => {
      let x = 60 + R() * 20;
      const by = y + 4;
      x = word(x, by, 1, 3) + 1.5;
      pen
        .begin(INK, x + 1.6, by - 5)
        .quad(x - 0.4, by - 1.5, x + 1.6, by + 2)
        .end();
      x = word(x + 3, by, 2, 2.6) + 1;
      pen
        .begin(INK, x, by - 5)
        .quad(x + 2, by - 1.5, x, by + 2)
        .end();
      x += 6;
      pen
        .begin(INK, x, by - 2.6)
        .line(x + 5, by - 2.7)
        .end();
      pen
        .begin(INK, x, by - 0.4)
        .line(x + 5, by - 0.5)
        .end();
      x += 9;
      word(x + 3, by - 4.5, 3, 2.4);
      pen
        .begin(INK, x, by - 2)
        .line(x + 20, by - 1.8)
        .end();
      word(x + 1, by + 4.2, 4, 2.4);
      y += 18;
    },
    automaton: () => {
      const cy = y + 12;
      const xs = [42, 82, 122] as const;
      const r = 5.5;
      pen
        .begin(INK, xs[0] - r - 12, cy)
        .line(xs[0] - r - 1, cy)
        .end();
      arrowHead(xs[0] - r - 1, cy, 0);
      xs.forEach((x, k) => {
        circle(x, cy, r);
        if (k === 2) circle(x, cy, r - 1.4);
        word(x - 2.6, cy + 1.2, 2, 1.8, LABEL);
      });
      for (let k = 0; k < 2; k++) {
        const x0 = (xs[k] ?? 0) + r + 0.5;
        const x1 = (xs[k + 1] ?? 0) - r - 0.5;
        pen
          .begin(INK, x0, cy - 1)
          .quad((x0 + x1) / 2, cy - 6, x1, cy - 1, 8)
          .end();
        arrowHead(x1, cy - 1, 0.5);
        word((x0 + x1) / 2 - 1, cy - 6.5, 1, 1.8, LABEL);
      }
      pen
        .begin(INK, xs[1] - 2.5, cy - r)
        .cubic(xs[1] - 7, cy - r - 11, xs[1] + 7, cy - r - 11, xs[1] + 2.5, cy - r)
        .end();
      arrowHead(xs[1] + 2.5, cy - r, 1.9);
      pen
        .begin(INK, xs[2] - 2, cy + r)
        .quad(xs[1], cy + r + 12, xs[0] + 2, cy + r, 10)
        .end();
      arrowHead(xs[0] + 2, cy + r, -2.2);
      word(xs[1] - 2, cy + r + 10.5, 1, 1.8, LABEL);
      y += 32;
    },
    table: () => {
      const cols = [L + 4, L + 34, L + 64, L + 94, L + 124];
      const rows = [y - 2, y + 6, y + 13, y + 20, y + 27];
      const c0 = cols[0] ?? 0;
      const c4 = cols[4] ?? 0;
      for (const ry of rows.slice(1, 4)) {
        pen
          .begin(RULE, c0 - 2, ry + R() * 0.4)
          .line(c4, ry + R() * 0.4)
          .end();
      }
      for (const cx of cols.slice(1, 4)) {
        pen
          .begin(RULE, cx + R() * 0.4, rows[0] ?? 0)
          .line(cx + R() * 0.4, rows[4] ?? 0)
          .end();
      }
      for (let r = 0; r < 4; r++) {
        for (let c = 0; c < 4; c++) {
          const head = r === 0;
          word(
            (cols[c] ?? 0) + 4,
            (rows[r] ?? 0) + 5.2,
            head ? 3 : 1 + Math.floor(R() * 3),
            2.1,
            head ? LABEL : INK,
          );
        }
      }
      y += 36;
    },
    bullets: () => {
      for (let k = 0; k < 3 && y < limit; k++) {
        pen
          .begin(DOT, L + 3, y - 1.4)
          .line(L + 3.2, y - 1.3)
          .end();
        textLine(L + 9, y, RM - 70 * R());
        y += 10;
      }
      y += 8;
    },
  };

  let automata = 0;
  let tables = 0;
  let formulas = 0;
  for (const block of plan.first ?? []) {
    if (y >= limit) break;
    if (block === 'band') blocks.paragraph(true);
    else blocks[block]();
    if (block === 'automaton') automata++;
    if (block === 'table') tables++;
    if (block === 'formula') formulas++;
  }
  while (y < limit) {
    const pick = R();
    if (pick < 0.12 && y < limit - 20) blocks.definition();
    else if (pick < 0.5) blocks.paragraph(false);
    else if (pick < 0.64 && formulas < 2 && y < limit - 16) {
      formulas++;
      blocks.formula();
    } else if (pick < 0.8 && automata < 1 && y < limit - 30) {
      automata++;
      blocks.automaton();
    } else if (tables < 1 && y < limit - 26) {
      tables++;
      blocks.table();
    } else blocks.bullets();
  }
  return pen.strokes;
}

// ---------------------------------------------------------------------------------------------
// The backend
// ---------------------------------------------------------------------------------------------

type Call = <K extends OpName>(name: K, args: Req<K>) => Promise<Res<K>>;

/**
 * A MockBackend that seeds itself through its own commands first. Calls and event subscriptions
 * wait until the seed is in; the latency of the options applies to calls from outside only.
 */
class DemoBackend extends MockBackend {
  readonly #latency: number;
  #ready: Promise<void> = Promise.resolve();

  constructor(options: MockOptions) {
    super({ ...options, latencyMs: 0, exportPageMs: options.latencyMs ?? 0 });
    this.#latency = options.latencyMs ?? 0;
  }

  /** Runs `work` with the backend's own calls, before any call from outside. */
  seed(work: (call: Call) => Promise<void>): void {
    const call: Call = (name, args) => super.call(name, args);
    this.#ready = work(call);
  }

  override async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    await this.#ready;
    if (this.#latency > 0) await new Promise((r) => setTimeout(r, this.#latency));
    return super.call(name, args);
  }

  override events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    let stop: (() => void) | undefined;
    let stopped = false;
    void this.#ready.then(() => {
      if (!stopped) stop = super.events(topics, onEvent);
    });
    return () => {
      stopped = true;
      stop?.();
    };
  }
}

/**
 * A MockBackend with the demo data: seven courses with their lectures and synthetic ink
 * (Theoretische Informatik with 8 lectures and 24 pages first in the library), one lecture of
 * Programmieren (Vorlesung 8) in the trash.
 *
 * Dates: the specs' dates (Vorlesung 8 of Theoretische Informatik on 6 December 2026) hold when
 * `now` is in the week from 13 December 2026, 09:00; at other times every date moves by whole
 * weeks, so weekdays and the library's order stay.
 */
export function demoBackend(language: DemoLanguage, options: MockOptions = {}): MockBackend {
  const base = options.now ?? Date.now;
  /** Set while seeding: the time the seeded rows are created at. */
  let at: number | undefined;
  const mock = new DemoBackend({ language, ...options, now: () => at ?? base() });
  const now = base();
  const shift = Math.floor((now - ANCHOR()) / WEEK_MS) * WEEK_MS;
  const time = ([y, mo, d, h, mi]: LecturePlan['at']) =>
    new Date(y, mo - 1, d, h, mi).getTime() + shift;
  const names = DEMO_COURSES[language];

  // Courses, lectures and the ink of first pages directly; later pages through `ink.add`.
  const later: {
    course: DocId;
    section: SectionId;
    at: number;
    ink: Uint8Array[];
    /** Strokes written onto the same page later, at `finish.at`. */
    finish?: { at: number; ink: Uint8Array[] };
  }[] = [];
  PLANS.forEach((plan, c) => {
    const first = plan.lectures[0];
    const created = (first ? time(first.at) : now) - DAY_MS;
    at = created;
    const course = mock.seedCourse({ title: names[c] ?? '', created_at: created });
    plan.lectures.forEach((lecture, i) => {
      const n = i + 1;
      const start = time(lecture.at);
      at = start;
      if (c === TRASHED.course && n === TRASHED.lecture) {
        // In the trash since one hour before `now`; its number stays taken.
        mock.seedLecture(course, n, start, now - HOUR_MS);
        return;
      }
      const { section, page: first } = mock.seedLecture(course, n, start);
      // The newest lecture of Theoretische Informatik is the one with readings to check
      // (docs/screens/latex-panel.md, "States").
      if (c === 0 && n === plan.lectures.length) mock.seedToCheck(section);
      lecture.pages.forEach((p, k) => {
        const t0 = start + k * 25 * 60_000;
        const ink = drawPage(c * 1_000_003 + n * 101 + (k + 1) * 7919, k + 1, p, t0);
        if (k === 0) {
          if (ink.length > 0) mock.seedInk(first, ink);
        } else if (c === 0 && n === plan.lectures.length && k === lecture.pages.length - 1) {
          // Theoretische Informatik, last page of Vorlesung 8: its last four strokes were
          // written on 12 December 2026, 18:00, so the course is the latest change in the
          // library and comes first.
          const split = Math.max(0, ink.length - 4);
          later.push({
            course,
            section,
            at: t0,
            ink: ink.slice(0, split),
            finish: { at: time([2026, 12, 12, 18, 0]), ink: ink.slice(split) },
          });
        } else later.push({ course, section, at: t0, ink });
      });
    });
  });
  at = undefined;

  mock.seed(async (call) => {
    const { session } = await call('session.open', {});
    const addInk = async (
      page: DocId,
      when: number,
      ink: Uint8Array[],
      new_page?: { course: DocId; section: SectionId },
    ) => {
      const records = ink.map((stroke) => ({ id: mock.newId(), stroke }));
      at = when;
      await call('ink.add', {
        session,
        page,
        ...(new_page ? { new_page } : {}),
        payload: encodeInkBatch({ page, rev: 0, records }),
      });
    };
    try {
      for (const p of later) {
        const id = mock.newId();
        await addInk(id, p.at, p.ink, { course: p.course, section: p.section });
        if (p.finish) await addInk(id, p.finish.at, p.finish.ink);
      }
    } finally {
      at = undefined;
      await call('session.close', { session });
    }
  });
  return mock;
}
