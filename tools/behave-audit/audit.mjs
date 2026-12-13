// The behave audit: counts the patterns of ui-ux-audit.json per check and file, and compares the
// counts with ui-ux-baseline.json (check -> file -> allowed count). A count above its baseline is a
// failure; a count below it means the baseline can be lowered. Node only, no dependencies.

import { readdirSync, readFileSync } from 'node:fs';
import { join, sep } from 'node:path';

/** Directories never worth walking. */
const PRUNE = new Set(['node_modules', '.git', 'target', 'dist', '.vite', 'paraglide']);

/**
 * Turns a glob into an anchored regular expression for repository-relative POSIX paths.
 * Supports `**`, `*`, `?` and `{a,b}`.
 * @param {string} glob
 * @returns {RegExp}
 */
export function globToRegExp(glob) {
  let re = '';
  let braces = 0;
  for (let i = 0; i < glob.length; i++) {
    const c = glob[i];
    if (c === '*') {
      if (glob[i + 1] === '*') {
        const slash = glob[i + 2] === '/';
        re += slash ? '(?:.*/)?' : '.*';
        i += slash ? 2 : 1;
      } else {
        re += '[^/]*';
      }
    } else if (c === '?') {
      re += '[^/]';
    } else if (c === '{') {
      braces++;
      re += '(?:';
    } else if (c === '}' && braces > 0) {
      braces--;
      re += ')';
    } else if (c === ',' && braces > 0) {
      re += '|';
    } else {
      re += c.replace(/[.+^$()|[\]\\]/g, '\\$&');
    }
  }
  return new RegExp(`^${re}$`);
}

/**
 * Compiles a check pattern. A leading inline flag group such as `(?i)` becomes a JavaScript flag;
 * inline flags anywhere else are not supported.
 * @param {string} pattern
 * @returns {RegExp}
 */
export function compilePattern(pattern) {
  let flags = 'g';
  let source = pattern;
  const inline = /^\(\?([a-z]+)\)/.exec(source);
  if (inline) {
    for (const f of inline[1]) {
      if (f !== 'i' && f !== 's' && f !== 'm') {
        throw new Error(`unsupported inline flag (?${f}) in ${pattern}`);
      }
      if (!flags.includes(f)) flags += f;
    }
    source = source.slice(inline[0].length);
  }
  if (/\(\?[a-z]+\)/.test(source)) {
    throw new Error(`inline flags are only supported at the start: ${pattern}`);
  }
  return new RegExp(source, flags);
}

/** The fixed part of a glob before its first wildcard, as a directory to start walking from. */
function staticPrefix(glob) {
  const wild = glob.search(/[*?{]/);
  const head = wild === -1 ? glob : glob.slice(0, wild);
  return head.includes('/') ? head.slice(0, head.lastIndexOf('/')) : '';
}

/** Every file under `dir`, as repository-relative POSIX paths. */
function walk(root, dir, out) {
  let entries;
  try {
    entries = readdirSync(join(root, dir), { withFileTypes: true });
  } catch {
    return;
  }
  for (const e of entries) {
    const rel = dir ? `${dir}/${e.name}` : e.name;
    if (e.isDirectory()) {
      if (!PRUNE.has(e.name)) walk(root, rel, out);
    } else if (e.isFile()) {
      out.add(rel);
    }
  }
}

/**
 * The files the config selects, sorted.
 * @param {string} root
 * @param {{include: string[], exclude?: string[]}} config
 */
export function selectFiles(root, config) {
  const include = config.include.map(globToRegExp);
  const exclude = (config.exclude ?? []).map(globToRegExp);
  const found = new Set();
  for (const dir of new Set(config.include.map(staticPrefix))) walk(root, dir, found);
  return [...found]
    .map((f) => f.split(sep).join('/'))
    .filter((f) => include.some((re) => re.test(f)) && !exclude.some((re) => re.test(f)))
    .sort();
}

/** 1-based line number of a character offset. */
function lineOf(text, offset) {
  let line = 1;
  for (let i = 0; i < offset; i++) if (text.charCodeAt(i) === 10) line++;
  return line;
}

/**
 * Counts every check over the selected files.
 * @param {string} root
 * @param {object} config the parsed ui-ux-audit.json
 * @returns {{files: number, checks: Record<string, {behave: string, fix: string, total: number,
 *   files: Record<string, number>, hits: {file: string, line: number, text: string}[]}>}}
 */
export function runAudit(root, config) {
  const files = selectFiles(root, config);
  const checks = {};
  const compiled = Object.entries(config.checks).map(([name, check]) => [
    name,
    check,
    compilePattern(check.pattern),
    (check.skip ?? []).map(globToRegExp),
  ]);
  for (const [name, check] of compiled) {
    checks[name] = { behave: check.behave, fix: check.fix, total: 0, files: {}, hits: [] };
  }
  for (const file of files) {
    const text = readFileSync(join(root, file), 'utf8');
    for (const [name, check, re, skip] of compiled) {
      if (skip.some((s) => s.test(file))) continue;
      if (check.with && !text.includes(check.with)) continue;
      re.lastIndex = 0;
      let count = 0;
      for (const m of text.matchAll(re)) {
        count++;
        checks[name].hits.push({ file, line: lineOf(text, m.index), text: m[0].trim() });
      }
      if (count > 0) {
        checks[name].files[file] = count;
        checks[name].total += count;
      }
    }
  }
  return { files: files.length, checks };
}

/**
 * Compares counts with the baseline.
 * @returns {{rises: {check: string, file: string, count: number, allowed: number}[],
 *   falls: {check: string, file: string, count: number, allowed: number}[]}}
 */
export function compare(result, baseline) {
  const rises = [];
  const falls = [];
  for (const [check, r] of Object.entries(result.checks)) {
    const allowed = baseline[check] ?? {};
    for (const [file, count] of Object.entries(r.files)) {
      const max = allowed[file] ?? 0;
      if (count > max) rises.push({ check, file, count, allowed: max });
    }
    for (const [file, max] of Object.entries(allowed)) {
      const count = r.files[file] ?? 0;
      if (count < max) falls.push({ check, file, count, allowed: max });
    }
  }
  return { rises, falls };
}

/** The current counts in baseline form (only checks and files with hits, plus empty checks). */
export function toBaseline(result) {
  const out = {};
  for (const [check, r] of Object.entries(result.checks)) out[check] = { ...r.files };
  return out;
}
