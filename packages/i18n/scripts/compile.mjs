#!/usr/bin/env node
// @ts-check
// Compiles messages/{de,en}.json into typed, tree-shakable message functions in paraglide/.
//
//   node scripts/compile.mjs           compile once (pnpm build; also runs on pnpm install)
//   node scripts/compile.mjs --watch   compile again whenever a message file changes
//
// The inlang plugin is loaded from node_modules (project.inlang/settings.json), not from a CDN,
// so the build works offline and in CI.
//
// Locale order: an explicit choice of the person ("custom-choice"), then the system languages
// (navigator.languages), then English for systems in neither German nor English.
//
// The choice is a custom strategy, not Paraglide's "localStorage": on first use Paraglide writes
// the detected locale into every strategy that can store one, so the system language of the first
// start would turn into a fixed choice. The UI defines "custom-choice" at startup
// (packages/ui/src/lib/locale.ts); only an explicit pick in the settings stores a value.

import { watch } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compile } from '@inlang/paraglide-js';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

async function run() {
  const started = performance.now();
  await compile({
    project: join(root, 'project.inlang'),
    outdir: join(root, 'paraglide'),
    strategy: ['custom-choice', 'preferredLanguage', 'baseLocale'],
    outputStructure: 'message-modules',
    emitTsDeclarations: true,
    emitReadme: false,
  });
  console.log(`paraglide: compiled in ${Math.round(performance.now() - started)} ms`);
}

await run();

if (process.argv.includes('--watch')) {
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  const again = () => {
    clearTimeout(timer);
    timer = setTimeout(() => run().catch((e) => console.error(e)), 100);
  };
  watch(join(root, 'messages'), again);
  watch(join(root, 'project.inlang'), again);
  console.log('paraglide: watching messages/ and project.inlang/');
}
