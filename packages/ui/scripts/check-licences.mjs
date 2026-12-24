#!/usr/bin/env node
// @ts-check
// Licence gate for the JavaScript that ships: the production dependencies of the UI and of every
// workspace package it uses. Development tools (Playwright, axe-core) are not bundled and are not
// checked here; cargo-deny covers the Rust side with the same list (deny.toml). What the build
// takes from a development dependency (the Lucide icons) is in licenses/npm.json, which
// `cargo xtask licenses` checks.
//
//   node scripts/check-licences.mjs     exit 1 when a shipped package has another licence

import { execFileSync } from 'node:child_process';
import { satisfies } from './spdx.mjs';

/**
 * The plan's licence list (Architektur, Lizenz-Gate): the app is MIT. CC0-1.0 is allowed only as
 * an alternative licence, which an OR with one of these already satisfies, so it has no entry.
 * Unicode-3.0 is allowed for Unicode data only: such a package gets a named exception below.
 */
const ALLOWED = new Set([
  'MIT',
  'Apache-2.0',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'Zlib',
  'OFL-1.1',
]);

/** Named exceptions, package name to its exact licence field. None ships in the UI today. */
const EXCEPTIONS = new Map(/** @type {[string, string][]} */ ([]));

/** The three dots are for the workspace packages below: pdf.js, for one, comes through ink. */
const PACKAGES = ['@paigares/ui...'];

/** @param {string} licence */
function allowed(licence) {
  try {
    return satisfies(licence, ALLOWED);
  } catch {
    // "SEE LICENSE IN ...", "UNLICENSED" and other text that is not an SPDX expression.
    return false;
  }
}

function pnpm(/** @type {string[]} */ args) {
  // Under `pnpm run`, npm_execpath is pnpm's own script; run it with this Node.
  const own = process.env['npm_execpath'];
  return own && /\.(c?js|mjs)$/.test(own)
    ? execFileSync(process.execPath, [own, ...args], { encoding: 'utf8' })
    : execFileSync('pnpm', args, { encoding: 'utf8' });
}

const report = JSON.parse(
  pnpm(['licenses', 'list', '--prod', '--json', ...PACKAGES.flatMap((p) => ['--filter', p])]),
);

/** @type {string[]} */
const problems = [];
let count = 0;
for (const [licence, packages] of Object.entries(report)) {
  for (const pkg of /** @type {{ name: string, versions: string[] }[]} */ (packages)) {
    count += 1;
    if (allowed(licence) || EXCEPTIONS.get(pkg.name) === licence) continue;
    problems.push(`${pkg.name}@${pkg.versions.join(', ')}: ${licence}`);
  }
}

if (problems.length > 0) {
  console.error(`Licences outside the allowed list:\n  ${problems.join('\n  ')}`);
  process.exitCode = 1;
} else {
  console.log(`licences: ${count} shipped packages, all allowed`);
}
