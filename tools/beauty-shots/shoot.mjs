#!/usr/bin/env node
// tools/beauty-shots v2: screenshots and metrics for the beauty and practicality round (plan,
// "Qualität", step 3; .claude/skills/schoenheit). It serves the production build of @paigares/ui
// with the MockBackend's demo data (`?mock=demo`), walks every screen and state of the Test 1
// specs in docs/screens/, and writes one PNG and one metrics file per shot, plus metrics.json
// with all of them.
//
//   node tools/beauty-shots/shoot.mjs [--out DIR] [--url URL] [--screens a,b] [--states a,b]
//                                     [--sizes all|plan] [--themes house|all] [--locale de|en]
//                                     [--scale N] [--dist DIR] [--no-build]
//
// Sizes: 412×915, 800×1280, 1280×800 and R1 (BEAUTY_R1=WxH, default 1920×1080 until
// tools/devicecheck records R1's resolution). House theme light and dark everywhere; with
// --themes all, Bibliothek and Editor also in all 19 themes at 1280×800. Shots go to the scratch
// folder (default: $TMPDIR/paigares-beauty-shots/<date>), never into the repository.
//
// Browsers: PLAYWRIGHT_CHROMIUM_EXECUTABLE, else the Chromium Playwright installed.

import { spawn } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { collectMetrics } from './metrics.mjs';
import { STATES } from './states.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
// Playwright is a dependency of the e2e package; resolve it from there.
const { chromium } = createRequire(join(root, 'e2e/package.json'))('@playwright/test');

function args(argv) {
  const out = {
    out: join(tmpdir(), 'paigares-beauty-shots', new Date().toISOString().slice(0, 10)),
    url: undefined,
    screens: undefined,
    states: undefined,
    sizes: 'plan',
    themes: 'house',
    locale: 'de',
    scale: 1,
    dist: undefined,
    build: true,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const next = () => argv[++i];
    if (a === '--out') out.out = next();
    else if (a === '--url') out.url = next();
    else if (a === '--screens') out.screens = next().split(',');
    else if (a === '--states') out.states = next().split(',');
    else if (a === '--scale') out.scale = Number(next());
    else if (a === '--dist') out.dist = next();
    else if (a === '--sizes') out.sizes = next();
    else if (a === '--themes') out.themes = next();
    else if (a === '--locale') out.locale = next();
    else if (a === '--no-build') out.build = false;
    else throw new Error(`unknown argument ${a}`);
  }
  return out;
}

function r1() {
  const [w, h] = (process.env.BEAUTY_R1 ?? '1920x1080').split('x').map(Number);
  return { name: 'r1', width: w, height: h, touch: true };
}

/** The plan's sizes for the round (step 3). Touch where the device has it. */
export function sizes(which) {
  const plan = [
    { name: '412x915', width: 412, height: 915, touch: true },
    { name: '800x1280', width: 800, height: 1280, touch: true },
    { name: '1280x800', width: 1280, height: 800, touch: false },
    r1(),
  ];
  return which === 'all' ? [...plan, { name: '360x800', width: 360, height: 800, touch: true }] : plan;
}

function run(command, argv, options = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, argv, { cwd: root, stdio: 'inherit', ...options });
    child.on('exit', (code) => (code === 0 ? resolve() : reject(new Error(`${command} ${code}`))));
  });
}

/** `--outDir` for vite build and preview: a separate build lets several rounds run at once. */
function outDir(opts) {
  return opts.dist ? ['--outDir', opts.dist] : [];
}

async function serve(opts) {
  const port = 4175 + Math.floor(Math.random() * 100);
  const child = spawn(
    'pnpm',
    [
      '--filter', '@paigares/ui', 'exec', 'vite', 'preview', ...outDir(opts),
      '--host', '127.0.0.1', '--port', String(port), '--strictPort', '--bypass-lock',
    ],
    { cwd: root, stdio: 'ignore' },
  );
  const url = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 100; i++) {
    try {
      const res = await fetch(url);
      if (res.ok) return { url, stop: () => child.kill() };
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  child.kill();
  throw new Error('vite preview did not start');
}

async function themeIds() {
  const json = JSON.parse(
    await readFile(join(root, 'packages/design/generated/themes.json'), 'utf8'),
  );
  return json.variants.map((v) => ({ id: v.id, tone: v.tone }));
}

async function main() {
  const opts = args(process.argv.slice(2));
  if (!opts.url && opts.build) {
    // Messages compiled before an edit of messages/{de,en}.json would show outdated texts.
    await run('pnpm', ['--filter', '@paigares/i18n', 'run', 'compile:if-stale']);
    // `--dist` calls vite directly, past the UI build script that makes the ink engine's WASM.
    if (opts.dist) await run('pnpm', ['--filter', '@paigares/ink', 'build']);
    const build = opts.dist ? ['exec', 'vite', 'build', ...outDir(opts), '--emptyOutDir'] : ['build'];
    await run('pnpm', ['--filter', '@paigares/ui', ...build]);
  }
  const server = opts.url ? { url: opts.url, stop: () => {} } : await serve(opts);
  await mkdir(opts.out, { recursive: true });
  const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
  const browser = await chromium.launch(executablePath ? { executablePath } : {});
  const all = [];
  const states = STATES.filter(
    (s) =>
      (!opts.screens || opts.screens.includes(s.screen)) &&
      (!opts.states || opts.states.includes(s.name)),
  );
  const variants = await themeIds();
  try {
    for (const size of sizes(opts.sizes)) {
      for (const state of states) {
        const themes = [
          { id: 'paigares-light', tone: 'light' },
          { id: 'paigares-dark', tone: 'dark' },
        ];
        if (opts.themes === 'all' && state.allThemes && size.name === '1280x800') {
          themes.push(...variants.filter((v) => !v.id.startsWith('paigares-')));
        }
        for (const theme of themes) {
          const shot = await take(browser, server.url, size, state, theme, opts);
          if (shot) all.push(shot);
        }
      }
    }
  } finally {
    await browser.close();
    server.stop();
  }
  await writeFile(join(opts.out, 'metrics.json'), `${JSON.stringify(all, null, 2)}\n`);
  const failing = all.filter((s) => s.caps.length > 0);
  console.log(`beauty-shots: ${all.length} shots in ${opts.out}; ${failing.length} hit a cap`);
  for (const s of failing) console.log(`  ${s.name}: ${s.caps.join('; ')}`);
}

async function take(browser, url, size, state, theme, opts) {
  if (state.only && !state.only(size)) return undefined;
  const context = await browser.newContext({
    viewport: { width: size.width, height: size.height },
    deviceScaleFactor: opts.scale,
    hasTouch: size.touch,
    isMobile: size.width < 600 && size.touch,
    locale: opts.locale === 'en' ? 'en-GB' : 'de-DE',
    colorScheme: theme.tone,
    reducedMotion: 'reduce',
  });
  const page = await context.newPage();
  const errors = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(e.message));
  // The theme as a stored choice, so the app applies it from the first paint.
  await page.addInitScript((t) => {
    localStorage.setItem(
      'paigares.theme',
      JSON.stringify({
        appearance: t.tone,
        light: t.tone === 'light' ? t.id : 'paigares-light',
        dark: t.tone === 'dark' ? t.id : 'paigares-dark',
      }),
    );
  }, theme);
  const name = `${state.name}-${size.name}-${theme.id}`;
  try {
    await page.goto(`${url}/${state.query ?? '?mock=demo'}`);
    await page.locator('main, .editor').first().waitFor({ timeout: 15_000 });
    await state.setup(page, size);
    // The editor's tiles: shot once every screen of them is painted at the current zoom, not
    // while the renderer is still at work (packages/ink/src/render/tiles.ts, `data-tiles`).
    await page.waitForFunction(
      () => [...document.querySelectorAll('[data-tiles]')].every((e) => e.dataset.tiles === 'ready'),
      undefined,
      { timeout: 10_000 },
    );
    await page.waitForTimeout(state.settle ?? 150);
    await page.screenshot({ path: join(opts.out, `${name}.png`) });
    const metrics = await collectMetrics(page, { screen: state.screen, width: size.width });
    metrics.consoleErrors = errors;
    const shot = { name, screen: state.screen, state: state.name, size: size.name, theme: theme.id, ...metrics };
    shot.caps = caps(shot, size);
    await writeFile(join(opts.out, `${name}.json`), `${JSON.stringify(shot, null, 2)}\n`);
    return shot;
  } catch (error) {
    const shot = { name, screen: state.screen, state: state.name, size: size.name, theme: theme.id, failed: String(error), consoleErrors: errors };
    shot.caps = [`state not captured: ${String(error).split('\n')[0]}`];
    return shot;
  } finally {
    await context.close();
  }
}

/** The caps of the round (schoenheit step 4) that metrics alone decide. */
export function caps(shot, size) {
  const out = [];
  const budget = size.width < 600 || size.height < 480 ? 8 : 12;
  if (shot.controlsAtRest > budget) out.push(`controls ${shot.controlsAtRest} > ${budget}`);
  if (shot.contextControls > 6) out.push(`context surface ${shot.contextControls} > 6`);
  if (shot.pageShare !== null) {
    const min = size.width < 600 || size.height < 480 ? 0.8 : size.width < 840 ? 0.88 : 0.9;
    if (shot.pageShare < min) out.push(`page share ${shot.pageShare} < ${min}`);
  }
  const target = size.touch ? 48 : 40;
  if (shot.smallestTarget !== null && shot.smallestTarget < target) {
    out.push(`smallest target ${shot.smallestTarget} < ${target}`);
  }
  if (shot.smallestFont !== null && shot.smallestFont < 12) out.push(`font ${shot.smallestFont} < 12`);
  if (shot.overflow > 0) out.push(`overflow ${shot.overflow}px`);
  if (shot.consoleErrors.length > 0) out.push(`${shot.consoleErrors.length} console errors`);
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await main();
}
