// Helpers for the editor specs against the MockBackend: a pen through CDP, and a probe inside
// the page that sits between the UI and the mock. The probe notes every call to the core and
// every change of the DOM together with whether the pen was down at that moment, and it can make
// the core slow or make it fail, which is how the specs open the windows the review findings of
// 13 December 2026 are about.

import { expect, type CDPSession, type Locator, type Page } from '@playwright/test';

export const mockOf = 'paigaresMock';
const probeOf = 'paigaresProbe';

type Call = (name: string, args: object) => Promise<unknown>;

/** What the probe does to the core's answers. */
export interface Faults {
  /** The first `ink.add` fails: `retry` with a retryable error, `refuse` for good. */
  firstAdd?: 'retry' | 'refuse';
  /**
   * Saving is down: every `ink.add` fails with an error that allows a retry, until
   * `setFaults` takes this back.
   */
  adds?: 'retry';
  /** Operations the core refuses for good, every time. */
  refuse?: string[];
  /**
   * A slow disk: milliseconds until the core does the work of an operation. Its answer and its
   * events come after that, together.
   */
  slow?: Record<string, number>;
  /**
   * A late answer: the core does the work at once, and the answer takes this many milliseconds
   * to arrive. It shows the core as it was when the call started.
   */
  late?: Record<string, number>;
}

/** One call of the UI to the core, as the probe saw it. */
export interface Seen {
  op: string;
  /** The pen was down when the call was made. */
  down: boolean;
  /** The call was made in the task of a pen-up: by its handlers or their microtasks. */
  atLift: boolean;
}

interface ProbeState {
  raw: Call;
  calls: Seen[];
  mutations: string[];
  down: boolean;
  lifting: boolean;
  faults: Faults;
}

/**
 * Installs the probe. From then on `calls(page)` and `mutations(page)` tell what the UI did,
 * and `core(page, …)` reaches the mock without being counted.
 */
export async function probe(page: Page, faults: Faults = {}): Promise<void> {
  await page.evaluate(
    async ([mockName, probeName, initial]) => {
      const w = globalThis as unknown as Record<string, unknown>;
      const mock = w[mockName as string] as { call: Call };
      const raw = mock.call.bind(mock);
      const state: ProbeState = {
        raw,
        calls: [],
        mutations: [],
        down: false,
        lifting: false,
        faults: initial as Faults,
      };
      w[probeName as string] = state;
      // The class of the UI's own errors, so a made-up failure is one the UI may retry.
      const BackendError: new (error: object) => Error = await raw('no.such.operation', {}).then(
        () => Error as never,
        (e: Error) => e.constructor as never,
      );
      // Capture on the window: the pen counts as down before the ink engine sees the contact
      // and as up before the engine handles the lift.
      for (const [type, down] of [
        ['pointerdown', true],
        ['pointerup', false],
        ['pointercancel', false],
      ] as const) {
        addEventListener(
          type,
          () => {
            state.down = down;
            if (down) return;
            // True for the rest of this task, microtasks included; a timer is a later task.
            state.lifting = true;
            setTimeout(() => (state.lifting = false), 0);
          },
          true,
        );
      }
      mock.call = async (op, args) => {
        state.calls.push({ op, down: state.down, atLift: state.lifting });
        if (op === 'ink.add' && (state.faults.firstAdd || state.faults.adds)) {
          const kind = state.faults.firstAdd ?? state.faults.adds;
          delete state.faults.firstAdd;
          throw kind === 'retry'
            ? new BackendError({ code: 'internal', msg_key: 'error.internal', retryable: true })
            : new Error('refused by the probe');
        }
        if (state.faults.refuse?.includes(op)) throw new Error('refused by the probe');
        const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
        const slow = state.faults.slow?.[op] ?? 0;
        if (slow > 0) await sleep(slow);
        const answer = raw(op, args);
        const late = state.faults.late?.[op] ?? 0;
        if (late > 0) {
          answer.catch(() => {});
          await sleep(late);
        }
        return answer;
      };
      new MutationObserver((records) => {
        if (!state.down) return;
        for (const r of records) {
          const el = (r.target.nodeType === 1 ? r.target : r.target.parentElement) as Element;
          const cls = typeof el?.className === 'string' ? el.className : '';
          state.mutations.push(
            `${r.type} ${el?.nodeName.toLowerCase() ?? '?'}.${cls} ${r.attributeName ?? ''}`.trim(),
          );
        }
      }).observe(document.documentElement, {
        subtree: true,
        childList: true,
        attributes: true,
        characterData: true,
      });
    },
    [mockOf, probeOf, faults] as const,
  );
}

/** Changes what the installed probe does to the core's answers, from the next call on. */
export async function setFaults(page: Page, faults: Faults): Promise<void> {
  await page.evaluate(
    ([name, next]) => {
      const state = (globalThis as unknown as Record<string, ProbeState>)[name];
      if (!state) throw new Error('the probe is not installed');
      state.faults = next;
    },
    [probeOf, faults] as const,
  );
}

/** The UI's calls to the core since the probe was installed, oldest first. */
export function calls(page: Page): Promise<Seen[]> {
  return page.evaluate(
    (name) => (globalThis as unknown as Record<string, ProbeState>)[name]?.calls ?? [],
    probeOf,
  );
}

/** How often the UI called `op`. */
export async function count(page: Page, op: string): Promise<number> {
  return (await calls(page)).filter((c) => c.op === op).length;
}

/** The DOM changes that happened while the pen was down. */
export function mutations(page: Page): Promise<string[]> {
  return page.evaluate(
    (name) => (globalThis as unknown as Record<string, ProbeState>)[name]?.mutations ?? [],
    probeOf,
  );
}

/** A call to the mock that the probe neither counts nor slows down. */
export function core<T>(page: Page, op: string, args: object = {}): Promise<T> {
  return page.evaluate(
    ([mockName, probeName, o, a]) => {
      const w = globalThis as unknown as Record<string, unknown>;
      const state = w[probeName] as ProbeState | undefined;
      const mock = w[mockName] as { call: Call };
      return state ? state.raw(o, a) : mock.call(o, a);
    },
    [mockOf, probeOf, op, args] as const,
  ) as Promise<T>;
}

/** The course and lecture in the editor's address. */
export function placeOf(page: Page): { course: string; section: string } {
  const match = /\/course\/([0-9A-Z]{26})\/(?:lecture|section)\/([0-9A-Z]{26})/.exec(
    new URL(page.url()).hash,
  );
  if (!match?.[1] || !match[2]) throw new Error(`no lecture in ${page.url()}`);
  return { course: match[1], section: match[2] };
}

export interface PageRow {
  id: string;
  number: number;
  strokes: number;
  /** The lower edge of the page's ink in page units: which strokes it has, not only how many. */
  ink_bottom: number;
}

/** The pages of the lecture in the editor, as the core has them. */
export async function pagesOf(page: Page): Promise<PageRow[]> {
  const list = await core<{ pages: PageRow[] }>(page, 'page.list', placeOf(page));
  return list.pages;
}

/** Strokes per page of the lecture in the editor, as the core has them saved. */
export async function saved(page: Page): Promise<number[]> {
  return (await pagesOf(page)).map((p) => p.strokes);
}

/** Strokes and lower ink edge per page of the lecture in the editor, as the core has them. */
export async function inkOf(page: Page): Promise<{ strokes: number; bottom: number }[]> {
  return (await pagesOf(page)).map((p) => ({ strokes: p.strokes, bottom: p.ink_bottom }));
}

export async function editorReady(page: Page): Promise<void> {
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

/** Bibliothek → Kurs anlegen → name → Enter: Vorlesung 1 opens with its empty first page. */
export async function newCourse(page: Page, query = ''): Promise<void> {
  await page.goto(`/${query}`);
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill('Analysis');
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
}

export type Pen = (
  type: 'mousePressed' | 'mouseMoved' | 'mouseReleased',
  x: number,
  y: number,
) => Promise<unknown>;

/** Pen events through CDP (Chromium): mouse events with pointer type pen. */
export function pen(cdp: CDPSession): Pen {
  return (type, x, y) =>
    cdp.send('Input.dispatchMouseEvent', {
      type,
      x,
      y,
      pointerType: 'pen',
      button: 'left',
      buttons: type === 'mouseReleased' ? 0 : 1,
      clickCount: 1,
      force: 0.5,
    });
}

/** One pen contact along `points`. */
export async function path(cdp: CDPSession, points: [number, number][]): Promise<void> {
  const send = pen(cdp);
  const [first, ...rest] = points;
  if (!first) return;
  await send('mousePressed', first[0], first[1]);
  for (const [x, y] of rest) await send('mouseMoved', x, y);
  const last = rest.at(-1) ?? first;
  await send('mouseReleased', last[0], last[1]);
}

/** A short, slightly wavy line to the right of (x, y). */
export const dash = (x: number, y: number): [number, number][] => [
  [x, y],
  [x + 30, y + 4],
  [x + 60, y - 3],
  [x + 90, y + 2],
];

/**
 * One pen contact that starts at (x, y), stays down for `ms` while it moves slowly to the
 * right, and lifts. `during` runs once the pen is down.
 */
export async function hold(
  page: Page,
  cdp: CDPSession,
  x: number,
  y: number,
  ms: number,
  during?: () => Promise<void>,
): Promise<void> {
  const send = pen(cdp);
  await send('mousePressed', x, y);
  const end = Date.now() + ms;
  if (during) await during();
  let i = 0;
  while (Date.now() < end) {
    i += 1;
    await send('mouseMoved', x + i * 3, y + (i % 2) * 3);
    await page.waitForTimeout(50);
  }
  await send('mouseReleased', x + i * 3, y);
}

/** A tap with `fingers` fingers side by side at (x, y), through CDP touch events (Chromium). */
export async function fingerTap(
  cdp: CDPSession,
  x: number,
  y: number,
  fingers: 2 | 3,
): Promise<void> {
  const touchPoints = Array.from({ length: fingers }, (_, id) => ({
    x: x + id * 60,
    y,
    id,
    radiusX: 4,
    radiusY: 4,
  }));
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

export interface Clip {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The pixels of a part of the screen. */
export function shot(page: Page, clip: Clip): Promise<Buffer> {
  return page.screenshot({ clip, animations: 'disabled' });
}

/**
 * The pixels of a part of the screen once they have stood still for 300 ms. Use it for the
 * picture of the empty paper a test compares with later: on a busy machine the paper's pattern
 * is painted, and the view settles, a moment after the editor says it is ready.
 */
export async function stillShot(page: Page, clip: Clip): Promise<Buffer> {
  let last = await shot(page, clip);
  let same = 0;
  for (let tries = 0; same < 2; tries++) {
    if (tries >= 40) throw new Error('the screen does not stand still');
    await page.waitForTimeout(150);
    const next = await shot(page, clip);
    same = next.equals(last) ? same + 1 : 0;
    last = next;
  }
  return last;
}

/** The part of the screen a `dash` at (x, y) covers. */
export const around = (x: number, y: number): Clip => ({
  x: x - 10,
  y: y - 16,
  width: 110,
  height: 32,
});

/**
 * The contrast between the border of `button` and the fill of `ground` around it, in every theme
 * the page has. The app sets a theme the same way (`data-theme` on the root element).
 */
export async function edgeInThemes(
  page: Page,
  button: Locator,
  ground: Locator,
): Promise<Record<string, number>> {
  const [edge, fill] = [await button.elementHandle(), await ground.elementHandle()];
  return page.evaluate(
    ([edge, fill]) => {
      if (!edge || !fill) throw new Error('not on screen');
      const luminance = (colour: string) => {
        const [r = 0, g = 0, b = 0] = (colour.match(/[\d.]+/g) ?? []).map((v) => {
          const c = Number(v) / 255;
          return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const rules = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules]);
      const ids = rules.flatMap(
        (rule) => /^\[data-theme="([^"]+)"\]$/.exec(selectorOf(rule))?.[1] ?? [],
      );
      function selectorOf(rule: CSSRule) {
        return rule instanceof CSSStyleRule ? rule.selectorText : '';
      }
      const root = document.documentElement;
      const before = root.dataset['theme'];
      // A colour on its way (`transition`) would be read half way.
      for (const el of [edge, fill]) (el as HTMLElement).style.transition = 'none';
      const found = ids.map((id) => {
        root.dataset['theme'] = id;
        const [a, b] = [
          luminance(getComputedStyle(edge).borderTopColor),
          luminance(getComputedStyle(fill).backgroundColor),
        ];
        return [id, (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)];
      });
      if (before !== undefined) root.dataset['theme'] = before;
      return Object.fromEntries(found) as Record<string, number>;
    },
    [edge, fill] as const,
  );
}
