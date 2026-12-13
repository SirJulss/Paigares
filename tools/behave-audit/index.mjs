#!/usr/bin/env node
// Behave audit (ratchet). Counts the patterns of ui-ux-audit.json in the UI sources and fails when
// any count per check and file rises above ui-ux-baseline.json. Runs in pr-fast.
//
//   node tools/behave-audit/index.mjs                   check, exit 1 on a rise
//   node tools/behave-audit/index.mjs --json            the counts as JSON (for the lab's metrics)
//   node tools/behave-audit/index.mjs --write-baseline  store the current counts as the baseline;
//                                                      only after a decision, with a reason in the PR
// Options: --root <dir> (default: the repository), --config <file>, --baseline <file>.

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, resolve } from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

import { compare, runAudit, toBaseline } from './audit.mjs';

function parseArgs(argv) {
  const opts = { json: false, write: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--json') opts.json = true;
    else if (a === '--write-baseline') opts.write = true;
    else if (a === '--root' || a === '--config' || a === '--baseline') {
      const value = argv[++i];
      if (!value) throw new Error(`${a} needs a value`);
      opts[a.slice(2)] = value;
    } else throw new Error(`unknown option ${a}`);
  }
  return opts;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const root = resolve(opts.root ?? join(dirname(fileURLToPath(import.meta.url)), '..', '..'));
  const at = (p, fallback) => (p ? (isAbsolute(p) ? p : resolve(p)) : join(root, fallback));
  const configPath = at(opts.config, 'ui-ux-audit.json');
  const baselinePath = at(opts.baseline, 'ui-ux-baseline.json');

  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  const baseline = JSON.parse(readFileSync(baselinePath, 'utf8'));
  const result = runAudit(root, config);
  const { rises, falls } = compare(result, baseline);

  if (opts.write) {
    const next = { $comment: baseline.$comment, ...toBaseline(result) };
    writeFileSync(baselinePath, `${JSON.stringify(next, null, 2)}\n`);
    console.log(`Wrote ${baselinePath}.`);
    return 0;
  }

  if (opts.json) {
    const counts = Object.fromEntries(
      Object.entries(result.checks).map(([name, r]) => [name, r.total]),
    );
    console.log(JSON.stringify({ files: result.files, counts, rises, falls }, null, 2));
    return rises.length > 0 ? 1 : 0;
  }

  const unknown = Object.keys(baseline).filter((k) => !k.startsWith('$') && !result.checks[k]);
  for (const k of unknown) console.log(`warning: baseline lists ${k}, which ui-ux-audit.json lacks`);

  const annotate = process.env.GITHUB_ACTIONS === 'true';
  console.log(`Behave audit: ${result.files} files, ${Object.keys(result.checks).length} checks`);
  for (const [name, r] of Object.entries(result.checks)) {
    console.log(`  ${r.total === 0 ? 'ok  ' : 'hits'} ${name}: ${r.total}`);
  }
  for (const rise of rises) {
    const check = result.checks[rise.check];
    console.log(
      `\n${rise.check} in ${rise.file}: ${rise.count} hits, ${rise.allowed} allowed (${check.behave})`,
    );
    for (const hit of check.hits.filter((h) => h.file === rise.file)) {
      console.log(`  ${hit.file}:${hit.line}  ${hit.text}`);
      if (annotate) {
        console.log(`::error file=${hit.file},line=${hit.line}::${rise.check}: ${check.fix}`);
      }
    }
    console.log(`  Fix: ${check.fix}`);
  }
  for (const fall of falls) {
    console.log(
      `\n${fall.check} in ${fall.file} fell to ${fall.count} (baseline ${fall.allowed}): lower the baseline so it cannot rise again.`,
    );
  }
  if (rises.length > 0) {
    console.log('\nThe behave audit failed: a count rose above ui-ux-baseline.json.');
    return 1;
  }
  console.log('\nNo count rose above the baseline.');
  return 0;
}

try {
  process.exitCode = main();
} catch (e) {
  console.error(`behave-audit: ${e instanceof Error ? e.message : String(e)}`);
  process.exitCode = 2;
}
