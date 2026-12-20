// Budget rows 5, 7, 9 and 12 (docs/budgets.md) measured in the real app: the release build of
// `paigares-app` under Xvfb, on the synthetic 100-page course of
// `crates/testkit/examples/budgets.rs` (10 lectures of 10 pages, 198 strokes a page).
//
//   bash e2e/app/run.sh budgets
//
// What it measures, all on the page's own clock (`performance.now()`), none through WebDriver:
// - row 5: a real click (WebDriver sends GTK events) until the paint after the UI shows its
//   effect: switching tools, opening a menu, opening the page overview, jumping to a page;
// - row 7: the click on a lecture of the 100-page course until the paint after the page stack
//   accepts ink (`aria-busy="false"`), and the click on the course in the library until its
//   lectures are listed;
// - row 9: `ink.add` of one stroke through `call_bin` until the answer, which the core gives
//   only after the commit;
// - row 12: timers and animation frames that fire between 1 s and 6 s after the last input, and
//   the CPU time the app's processes use in that window.
//
// Xvfb has no GPU and no pen: paint times are software rendering, and the pen path (row 1 to 4)
// is not measured here. `PAIGARES_BUDGET_DATA` names the data directory with the course; the
// run changes it (it adds strokes), so `run.sh` makes a fresh one each time.

import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { App } from './harness.ts';
import { waitFor } from './webdriver.ts';

const ESCAPE = '';
const data = process.env['PAIGARES_BUDGET_DATA'];
if (!data) throw new Error('PAIGARES_BUDGET_DATA is not set: run bash e2e/app/run.sh budgets');

interface Stats {
  n: number;
  p50: number;
  p95: number;
  p99: number;
  max: number;
}

function stats(samples: number[]): Stats {
  const sorted = [...samples].sort((a, b) => a - b);
  const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.ceil(q * sorted.length) - 1)];
  const round = (v: number | undefined) => Math.round((v ?? Number.NaN) * 10) / 10;
  return {
    n: sorted.length,
    p50: round(at(0.5)),
    p95: round(at(0.95)),
    p99: round(at(0.99)),
    max: round(sorted.at(-1)),
  };
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * The probe inside the page. `arm(done)` waits for the next trusted click and then for `done()`
 * to hold (checked after every DOM change and every frame); the sample is the time from the
 * click's own timestamp to the task after the next animation frame, when that frame is painted.
 * It also counts every timer and animation frame callback with its time, for row 12, and keeps
 * the time of the last input.
 */
const PROBE = `
  if (!window.__pg) {
    const raf = window.requestAnimationFrame.bind(window);
    const timeout = window.setTimeout.bind(window);
    const interval = window.setInterval.bind(window);
    const pg = (window.__pg = { samples: [], wakeups: [], lastInput: performance.now(), armed: null });
    const afterPaint = (fn) => raf(() => { const c = new MessageChannel(); c.port1.onmessage = fn; c.port2.postMessage(0); });
    window.requestAnimationFrame = (cb) => raf((t) => { pg.wakeups.push(['frame', performance.now()]); cb(t); });
    window.setTimeout = (cb, ms, ...rest) => timeout(() => { pg.wakeups.push(['timer', performance.now()]); cb(...rest); }, ms);
    window.setInterval = (cb, ms, ...rest) => interval(() => { pg.wakeups.push(['interval', performance.now()]); cb(...rest); }, ms);
    const check = () => {
      const a = pg.armed;
      if (!a || a.t0 === undefined || a.waiting || !a.done()) return;
      a.waiting = true;
      afterPaint(() => { pg.samples.push(performance.now() - a.t0); pg.armed = null; });
    };
    const poll = () => { check(); if (pg.armed) raf(poll); };
    new MutationObserver(check).observe(document.documentElement, { subtree: true, childList: true, attributes: true });
    for (const type of ['pointerdown', 'pointerup', 'keydown', 'keyup', 'wheel', 'click']) {
      window.addEventListener(type, (e) => {
        if (!e.isTrusted) return;
        pg.lastInput = performance.now();
        if (type === 'click' && pg.armed && pg.armed.t0 === undefined) { pg.armed.t0 = e.timeStamp; raf(poll); }
      }, true);
    }
    pg.arm = (done) => { pg.armed = { done, t0: undefined, waiting: false }; };
  }`;

class Bench {
  readonly app: App;
  constructor(app: App) {
    this.app = app;
  }

  /** Installs the probe in the page that is loaded now. */
  async probe(): Promise<void> {
    await this.app.session.execute(PROBE);
  }

  /** Clicks through `click` and answers the ms from that click to the paint after `done` holds. */
  async timed(done: string, click: () => Promise<void>): Promise<number> {
    const before = await this.app.session.execute<number>(
      `window.__pg.arm(() => (${done})); return window.__pg.samples.length;`,
    );
    await click();
    const samples = await waitFor(
      `the effect: ${done}`,
      () => this.app.session.execute<number[]>('return window.__pg.samples;'),
      (s) => s.length > before,
    );
    return samples.at(-1) as number;
  }

  /** Timers and frames between 1 s and 6 s after the last input, and the CPU time used then. */
  async idle(): Promise<{ frames: number; timers: number; cpuMs: number; seenBefore: number }> {
    await sleep(1_000);
    const cpu0 = cpuTicks(this.app.pid);
    await sleep(5_000);
    const cpu1 = cpuTicks(this.app.pid);
    const { wakeups, lastInput } = await this.app.session.execute<{
      wakeups: [string, number][];
      lastInput: number;
    }>('return { wakeups: window.__pg.wakeups, lastInput: window.__pg.lastInput };');
    const quiet = wakeups.filter(([, at]) => at >= lastInput + 1_000 && at <= lastInput + 6_000);
    return {
      frames: quiet.filter(([kind]) => kind === 'frame').length,
      timers: quiet.filter(([kind]) => kind !== 'frame').length,
      // Linux counts CPU time in ticks of 10 ms.
      cpuMs: (cpu1 - cpu0) * 10,
      // Callbacks the probe counted while the app was in use: it is not blind.
      seenBefore: wakeups.filter(([, at]) => at < lastInput + 1_000).length,
    };
  }
}

/** CPU ticks (user and system) of a process and everything below it (the WebKit processes). */
function cpuTicks(root: number): number {
  const stat = new Map<number, { parent: number; ticks: number }>();
  for (const entry of readdirSync('/proc')) {
    if (!/^\d+$/.test(entry)) continue;
    try {
      // The fields after the command name, which may hold spaces: state, ppid, ..., utime, stime.
      const text = readFileSync(`/proc/${entry}/stat`, 'utf8');
      const rest = text.slice(text.lastIndexOf(')') + 2).split(' ');
      stat.set(Number(entry), {
        parent: Number(rest[1]),
        ticks: Number(rest[11]) + Number(rest[12]),
      });
    } catch {
      // Gone in the meantime.
    }
  }
  let total = 0;
  for (const [pid, s] of stat) {
    let at: number | undefined = pid;
    let parent = s.parent;
    while (at !== undefined && at !== root && at > 1) {
      at = parent;
      parent = stat.get(at)?.parent ?? 0;
    }
    if (at === root) total += s.ticks;
  }
  return total;
}

const results: Record<string, unknown> = {};
const lines: string[] = [];
const report = (row: string, what: string, budget: string, value: string, ok: boolean) =>
  lines.push(`| ${row} | ${what} | ${budget} | ${value} | ${ok ? 'inside' : 'MISSED'} |`);

const app = await App.start(data);
let failed = false;
try {
  const bench = new Bench(app);
  await bench.probe();
  const library = await app.core<{ courses: { id: string; title: string }[] }>('library.list');
  const course = library.courses[0];
  if (!course) throw new Error('the data directory has no course');
  // The lectures by number. The tests press links by their addresses: the course screen draws
  // its lectures as tiles and sheets whose labels change, the addresses stay.
  const { sections } = await app.core<{ sections: { id: string; number: number }[] }>(
    'course.get',
    { course: course.id },
  );
  const lectureOf = (number: number) => {
    const id = sections.find((s) => s.number === number)?.id;
    if (!id) throw new Error(`the course has no lecture ${number}`);
    return `/lecture/${id}`;
  };
  const courseLink = `/course/${course.id}`;

  // ----- row 12 on the library, before anything was touched -----
  const idleLibrary = await bench.idle();

  // ----- row 7: library → course → lecture, until the page accepts ink -----
  const toCourse: number[] = [];
  const toLecture: number[] = [];
  const lectureLinks = `document.querySelectorAll('a[href*="/lecture/"]').length`;
  for (let round = 0; round < 3; round++) {
    toCourse.push(await bench.timed(`${lectureLinks} >= 10`, () => app.pressHref(courseLink)));
    for (let lecture = 1; lecture <= 10; lecture++) {
      toLecture.push(
        await bench.timed(
          `document.querySelector('.stage')?.getAttribute('aria-busy') === 'false'`,
          () => app.pressHref(lectureOf(lecture)),
        ),
      );
      await app.act('nav.back');
      await waitFor(
        'the course screen',
        () => app.route(),
        (r) => r === `/course/${course.id}`,
      );
      await waitFor(
        'its lectures',
        () => app.session.execute<number>(`return ${lectureLinks};`),
        (n) => n >= 10,
      );
    }
    await app.act('nav.back');
    await waitFor(
      'the library',
      () => app.route(),
      (r) => r === '/',
    );
  }
  results['row7'] = { libraryToCourse: stats(toCourse), courseToWritablePage: stats(toLecture) };
  const open = stats(toLecture);
  const list = stats(toCourse);
  report(
    '7',
    'Lecture of the 100-page course: click until the first page accepts ink',
    '≤ 300 ms',
    `p50 ${open.p50}, p95 ${open.p95}, max ${open.max} ms (n = ${open.n})`,
    open.max <= 300,
  );
  lines.push(
    `| 7 | Course in the library: click until its lectures are listed (the step before) | | p50 ${list.p50}, max ${list.max} ms (n = ${list.n}) | |`,
  );

  // ----- the editor of lecture 1 for rows 5, 9 and 12 -----
  await app.pressHref(courseLink);
  await app.pressHref(lectureOf(1));
  await app.editorReady();
  const [, , , , section = '', , page = ''] = (await app.route()).split('/');

  // ----- row 5: UI actions -----
  const pressedIs = (action: string) =>
    `document.querySelector('[data-action="${action}"]')?.getAttribute('aria-pressed') === 'true'`;
  const tools: number[] = [];
  for (let i = 0; i < 10; i++) {
    // Every press changes the tool: Textmarker, Radierer, Stift, Radierer (the Lasso is in ⋮ on
    // a phone).
    for (const action of ['pen.marker', 'tool.eraser', 'pen.main', 'tool.eraser']) {
      tools.push(await bench.timed(pressedIs(action), () => app.act(action)));
    }
  }
  // Opening a menu: ⋮, 30 times. Until Test 3 the bar has no Ansicht (plan, "Ansicht bis
  // Test 3"), so ⋮ is the editor's only menu; it was 15 times ⋮ and 15 times Ansicht before.
  const menus: number[] = [];
  for (let i = 0; i < 30; i++) {
    menus.push(
      await bench.timed(`document.querySelector('[role="menu"]') !== null`, () =>
        app.act('more.open'),
      ),
    );
    await app.session.keys(ESCAPE);
    await waitFor('the menu to close', () =>
      app.session.execute<boolean>(`return document.querySelector('[role="menu"]') === null;`),
    );
  }
  const overview: number[] = [];
  const jumps: number[] = [];
  for (let i = 0; i < 15; i++) {
    // Seitenübersicht is in ⋮ until Test 3 (it was in Ansicht).
    await app.act('more.open');
    overview.push(
      await bench.timed(`document.querySelector('dialog[open] .page') !== null`, () =>
        app.pressItem('Page overview'),
      ),
    );
    const target = await waitFor('a page in the overview', () =>
      app.session.findXPath(`(//dialog//button[contains(@class, "page")])[${(i % 6) + 1}]`),
    );
    if (!target) throw new Error('the overview shows no page');
    // The sheet slides in for 200 ms, longer on a busy machine, and the driver refuses a click
    // on a target that moves or lies under something else. So wait until the page stands
    // still and is the topmost element at its centre; a timeout names what covers it.
    await waitFor(
      'the page in the overview to stand still within reach',
      () =>
        app.session.execute<string>(
          `const el = document.querySelectorAll('dialog[open] button.page')[${i % 6}];
           if (!el) return 'no page';
           el.scrollIntoView({ block: 'nearest' });
           const r = el.getBoundingClientRect();
           const at = Math.round(r.x) + ',' + Math.round(r.y);
           const still = window.__paigaresLastAt === at;
           window.__paigaresLastAt = at;
           const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
           if (!el.contains(top)) return 'under ' + (top ? top.tagName + '.' + top.className : 'nothing');
           return still ? 'ok' : 'moving';`,
        ),
      (state) => state === 'ok',
    );
    jumps.push(
      await bench.timed(`document.querySelector('dialog[open]') === null`, () =>
        app.session.click(target),
      ),
    );
  }
  const actions = {
    switchTool: stats(tools),
    openMenu: stats(menus),
    openPageOverview: stats(overview),
    jumpToPage: stats(jumps),
  };
  results['row5'] = actions;
  for (const [name, s] of Object.entries(actions)) {
    report(
      '5',
      `UI action ${name}: click until painted`,
      'p95 ≤ 100 ms',
      `p50 ${s.p50}, p95 ${s.p95}, max ${s.max} ms (n = ${s.n})`,
      s.p95 <= 100,
    );
  }

  // ----- row 9: saving one stroke, IPC and commit -----
  const { session } = await app.core<{ session: string }>('session.open');
  const saves = await app.session.executeAsync<number[]>(
    `const [session, page, count] = arguments;
     const invoke = window.__TAURI_INTERNALS__.invoke;
     const text = (s) => new TextEncoder().encode(s);
     const frame = (name, args, payload) => {
       const n = text(name), a = text(JSON.stringify(args));
       const f = new Uint8Array(10 + n.length + a.length + payload.length);
       const v = new DataView(f.buffer);
       f.set([0x50, 0x47, 0x43, 0x31], 0); v.setUint16(4, n.length, true); f.set(n, 6);
       v.setUint32(6 + n.length, a.length, true); f.set(a, 10 + n.length); f.set(payload, 10 + n.length + a.length);
       return f;
     };
     // A stroke of this page, as the core stores it: the first record of its ink batch.
     const ink = new Uint8Array(await invoke('call_bin', frame('ink.page', { page }, new Uint8Array(0))));
     const length = new DataView(ink.buffer).getUint32(36 + 20, true);
     const stroke = ink.slice(36 + 24, 36 + 24 + length);
     const batch = () => {
       const b = new Uint8Array(36 + 24 + stroke.length);
       const v = new DataView(b.buffer);
       b.set(ink.slice(0, 24), 0);            // magic, version, page id
       v.setUint32(32, 1, true);              // one record; rev stays 0
       const id = crypto.getRandomValues(new Uint8Array(16));
       const ms = BigInt(Date.now());
       for (let i = 0; i < 6; i++) id[i] = Number((ms >> BigInt(8 * (5 - i))) & 0xffn);
       id[6] = 0x70 | (id[6] & 0x0f); id[8] = 0x80 | (id[8] & 0x3f);
       b.set(id, 36); v.setUint32(36 + 20, stroke.length, true); b.set(stroke, 36 + 24);
       return b;
     };
     const times = [];
     for (let i = 0; i < count; i++) {
       const f = frame('ink.add', { session, page }, batch());
       const t0 = performance.now();
       await invoke('call_bin', f);
       times.push(performance.now() - t0);
     }
     return times;`,
    session,
    page,
    300,
  );
  const save = stats(saves);
  results['row9'] = save;
  report(
    '9',
    'Saving one stroke: `ink.add` over IPC until the answer after the commit',
    'p95 ≤ 50 ms',
    `p50 ${save.p50}, p95 ${save.p95}, p99 ${save.p99}, max ${save.max} ms (n = ${save.n})`,
    save.p95 <= 50,
  );
  const pages = await app.core<{ pages: { id: string; strokes: number }[] }>('page.list', {
    course: course.id,
    section,
  });
  const saved = pages.pages.find((p) => p.id === page)?.strokes ?? 0;
  if (saved < 300) throw new Error(`only ${saved} strokes on the page after 300 saves`);

  // ----- row 12: the editor at rest, after a stroke and after a menu -----
  await app.act('pen.main');
  await app.session.stroke(
    'mouse',
    await app.onPage([0.2, 0.3, 0.4, 0.5].map((x, i) => ({ x, y: 0.1 + (i % 2) * 0.01 }))),
  );
  const idleAfterStroke = await bench.idle();
  await app.act('more.open');
  await app.session.keys(ESCAPE);
  const idleAfterMenu = await bench.idle();
  const middle = (await app.onPage([{ x: 0.5, y: 0.3 }]))[0];
  if (middle) await app.session.wheel(middle, 400);
  const idleAfterScroll = await bench.idle();
  const idle = {
    library: idleLibrary,
    editorAfterStroke: idleAfterStroke,
    editorAfterMenu: idleAfterMenu,
    editorAfterScroll: idleAfterScroll,
  };
  results['row12'] = idle;
  for (const [name, i] of Object.entries(idle)) {
    report(
      '12',
      `At rest, ${name}: 1 s to 6 s after the last input`,
      'no timer, no frame',
      `${i.timers} timers, ${i.frames} frames, ${i.cpuMs} ms CPU in 5 s (${i.seenBefore} callbacks counted before)`,
      i.timers + i.frames === 0,
    );
  }
  if (idleAfterMenu.seenBefore === 0) throw new Error('the probe counted no timer or frame at all');
} catch (error) {
  failed = true;
  console.error(error);
} finally {
  await app.stop();
}

const out = join(import.meta.dirname, 'test-results');
mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'budgets.json'), `${JSON.stringify(results, null, 2)}\n`);
console.log('| Row | Measured in the app under Xvfb | Budget | Value | |');
console.log('| --- | --- | --- | --- | --- |');
for (const line of lines) console.log(line);
console.log(`\nload average: ${readFileSync('/proc/loadavg', 'utf8').trim()}`);
if (failed || lines.some((line) => line.endsWith('MISSED |'))) process.exitCode = 1;
