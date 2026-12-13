#!/usr/bin/env node
// @ts-check
// Checks the UI messages: every key exists in every locale with the same inputs, no message is
// empty, and no message breaks the glossary (glossary.json). Exits with 1 on any finding.
//
//   node scripts/check-i18n.mjs            check messages/{de,en}.json
//   node scripts/check-i18n.mjs --json     print the findings as JSON
//
// The functions are exported for the tests in test/check-i18n.test.mjs.

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

/**
 * @typedef {{ texts: string[], inputs: Set<string> }} Message
 * @typedef {Map<string, Message>} Catalog
 * @typedef {{ kind: 'missing' | 'inputs' | 'empty' | 'avoid' | 'only' | 'rule' | 'glossary',
 *   locale: string, key: string, detail: string }} Finding
 * @typedef {{ id: string, de: string, en: string, only?: string[],
 *   avoid?: Record<string, string[]>, note?: string }} Term
 * @typedef {{ locales: string[], reason: string, words?: string[], text?: string[],
 *   pattern?: string, flags?: string, exact?: string[] }} Rule
 * @typedef {{ terms: Term[], rules: Rule[] }} Glossary
 */

const LETTER_OR_DIGIT = '[\\p{L}\\p{N}]';

/** Escapes a string for use inside a regular expression. */
function escapeRegExp(/** @type {string} */ s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/** A case-insensitive whole-word matcher that treats umlauts and ß as letters (unlike \b). */
export function wordPattern(/** @type {string} */ word) {
  return new RegExp(`(?<!${LETTER_OR_DIGIT})${escapeRegExp(word)}(?!${LETTER_OR_DIGIT})`, 'iu');
}

/** Placeholders like {name}, {count: number} and markup like {#b} become a neutral digit. */
function withoutPlaceholders(/** @type {string} */ text) {
  return text.replace(/(?<!\\)\{[^{}]*\}/g, '0');
}

/** Input names used in placeholders: {name} and {count: number}; markup {#b} {/b} is not one. */
function placeholderNames(/** @type {string} */ text) {
  const names = new Set();
  for (const match of text.matchAll(/(?<!\\)\{\s*([^{}#/:\s][^{}:\s]*)\s*(?::[^{}]*)?\}/g)) {
    names.add(/** @type {string} */ (match[1]));
  }
  return names;
}

/**
 * Flattens one messages file into key -> message. Nested objects become dotted keys; an array is
 * one complex message (declarations, selectors, match) as in the inlang message format.
 */
export function flatten(/** @type {Record<string, unknown>} */ json, prefix = '') {
  /** @type {Catalog} */
  const catalog = new Map();
  for (const [name, value] of Object.entries(json)) {
    if (name === '$schema') continue;
    const key = prefix ? `${prefix}.${name}` : name;
    if (typeof value === 'string') {
      catalog.set(key, { texts: [value], inputs: placeholderNames(value) });
    } else if (Array.isArray(value)) {
      /** @type {string[]} */
      const texts = [];
      const inputs = new Set();
      const locals = new Set();
      for (const entry of value) {
        const part = /** @type {{ declarations?: string[], match?: Record<string, string> }} */ (
          entry
        );
        for (const declaration of part.declarations ?? []) {
          const input = /^input\s+(\S+)/.exec(declaration);
          if (input) inputs.add(input[1]);
          const local = /^local\s+(\S+)\s*=/.exec(declaration);
          if (local) locals.add(local[1]);
        }
        for (const text of Object.values(part.match ?? {})) {
          texts.push(text);
          for (const name of placeholderNames(text)) if (!locals.has(name)) inputs.add(name);
        }
      }
      catalog.set(key, { texts, inputs });
    } else if (value !== null && typeof value === 'object') {
      for (const [k, v] of flatten(/** @type {Record<string, unknown>} */ (value), key)) {
        catalog.set(k, v);
      }
    } else {
      catalog.set(key, { texts: [String(value)], inputs: new Set() });
    }
  }
  return catalog;
}

/** Every key in every locale, the same inputs everywhere, no empty text. */
export function checkParity(/** @type {Record<string, Catalog>} */ catalogs) {
  /** @type {Finding[]} */
  const findings = [];
  const locales = Object.keys(catalogs);
  const allKeys = new Set(locales.flatMap((l) => [.../** @type {Catalog} */ (catalogs[l]).keys()]));
  for (const key of [...allKeys].sort()) {
    const present = locales.filter((l) => catalogs[l]?.has(key));
    for (const locale of locales) {
      const message = catalogs[locale]?.get(key);
      if (!message) {
        findings.push({
          kind: 'missing',
          locale,
          key,
          detail: `missing here, present in ${present.join(', ')}`,
        });
        continue;
      }
      if (message.texts.length === 0 || message.texts.some((t) => t.trim() === '')) {
        findings.push({ kind: 'empty', locale, key, detail: 'empty text' });
      }
    }
    const [first, ...rest] = present;
    if (first === undefined) continue;
    /** The sorted input names of `key` in a locale that has it. */
    const inputsIn = (/** @type {string} */ locale) =>
      [...(catalogs[locale]?.get(key)?.inputs ?? [])].sort();
    const reference = inputsIn(first);
    for (const locale of rest) {
      const inputs = inputsIn(locale);
      if (inputs.join(',') !== reference.join(',')) {
        findings.push({
          kind: 'inputs',
          locale,
          key,
          detail: `inputs {${inputs.join(', ')}} differ from ${first} {${reference.join(', ')}}`,
        });
      }
    }
  }
  return findings;
}

/** Throws when glossary.json does not have the expected shape. */
export function validateGlossary(/** @type {unknown} */ data) {
  const g = /** @type {Glossary} */ (data);
  if (!g || !Array.isArray(g.terms) || !Array.isArray(g.rules)) {
    throw new Error('glossary.json needs the arrays "terms" and "rules"');
  }
  for (const term of g.terms) {
    if (typeof term.id !== 'string' || typeof term.de !== 'string' || typeof term.en !== 'string') {
      throw new Error(`glossary term ${JSON.stringify(term)} needs id, de and en`);
    }
    for (const pattern of term.only ?? []) new RegExp(pattern);
  }
  for (const rule of g.rules) {
    const kinds = ['words', 'text', 'pattern', 'exact'].filter(
      (k) => /** @type {Record<string, unknown>} */ (rule)[k] !== undefined,
    );
    if (kinds.length !== 1 || !Array.isArray(rule.locales) || typeof rule.reason !== 'string') {
      throw new Error(
        `glossary rule ${JSON.stringify(rule)} needs locales, a reason and exactly one of words, text, pattern, exact`,
      );
    }
    if (rule.pattern !== undefined) new RegExp(rule.pattern, rule.flags);
  }
  return g;
}

/** Terms used in the wrong place, banned alternatives, and the style rules. */
export function checkGlossary(
  /** @type {Record<string, Catalog>} */ catalogs,
  /** @type {Glossary} */ glossary,
) {
  /** @type {Finding[]} */
  const findings = [];
  const seen = new Set();
  const report = (/** @type {Finding} */ finding) => {
    const id = `${finding.kind}|${finding.locale}|${finding.key}|${finding.detail}`;
    if (!seen.has(id)) {
      seen.add(id);
      findings.push(finding);
    }
  };
  const keyMatches = (/** @type {string[]} */ patterns, /** @type {string} */ key) =>
    patterns.some((p) => new RegExp(p).test(key));

  /** A word that is a term with `only` stays allowed in those keys. */
  const allowedByTerm = (
    /** @type {string} */ locale,
    /** @type {string} */ word,
    /** @type {string} */ key,
  ) =>
    glossary.terms.some((t) => {
      const own = /** @type {Record<string, string>} */ (/** @type {unknown} */ (t))[locale];
      return (
        own !== undefined &&
        own.toLowerCase() === word.toLowerCase() &&
        t.only !== undefined &&
        keyMatches(t.only, key)
      );
    });

  for (const [locale, catalog] of Object.entries(catalogs)) {
    for (const [key, message] of catalog) {
      const texts = message.texts.map(withoutPlaceholders);
      const has = (/** @type {RegExp} */ re) => texts.some((t) => re.test(t));

      for (const term of glossary.terms) {
        const own = /** @type {Record<string, string>} */ (/** @type {unknown} */ (term))[locale];
        if (term.only && own && !keyMatches(term.only, key) && has(wordPattern(own))) {
          report({
            kind: 'only',
            locale,
            key,
            detail: `"${own}" belongs only in keys matching ${term.only.join(' | ')} (${term.id})`,
          });
        }
        for (const word of term.avoid?.[locale] ?? []) {
          if (has(wordPattern(word)) && !allowedByTerm(locale, word, key)) {
            report({
              kind: 'avoid',
              locale,
              key,
              detail: `"${word}": say "${own}" (${term.id})`,
            });
          }
        }
      }

      for (const rule of glossary.rules) {
        if (!rule.locales.includes(locale)) continue;
        for (const word of rule.words ?? []) {
          if (has(wordPattern(word))) {
            report({ kind: 'rule', locale, key, detail: `"${word}": ${rule.reason}` });
          }
        }
        for (const text of rule.text ?? []) {
          if (texts.some((t) => t.includes(text))) {
            report({ kind: 'rule', locale, key, detail: `"${text}": ${rule.reason}` });
          }
        }
        if (rule.pattern !== undefined && has(new RegExp(rule.pattern, rule.flags))) {
          report({ kind: 'rule', locale, key, detail: `/${rule.pattern}/: ${rule.reason}` });
        }
        for (const exact of rule.exact ?? []) {
          if (texts.some((t) => t.trim().toLowerCase() === exact.toLowerCase())) {
            report({ kind: 'rule', locale, key, detail: `"${exact}": ${rule.reason}` });
          }
        }
      }
    }
  }
  return findings;
}

/** Loads the project's locales, messages and glossary from a package directory. */
export function loadProject(/** @type {string} */ root) {
  const read = (/** @type {string} */ path) => JSON.parse(readFileSync(join(root, path), 'utf8'));
  const settings = read('project.inlang/settings.json');
  const pattern = settings['plugin.inlang.messageFormat'].pathPattern;
  /** @type {Record<string, Catalog>} */
  const catalogs = {};
  for (const locale of settings.locales) {
    catalogs[locale] = flatten(read(pattern.replace('{locale}', locale)));
  }
  return { catalogs, glossary: validateGlossary(read('glossary.json')) };
}

/** Runs every check on a package directory. */
export function checkProject(/** @type {string} */ root) {
  const { catalogs, glossary } = loadProject(root);
  return {
    catalogs,
    findings: [...checkParity(catalogs), ...checkGlossary(catalogs, glossary)],
  };
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  const root = join(dirname(fileURLToPath(import.meta.url)), '..');
  const { catalogs, findings } = checkProject(root);
  if (process.argv.includes('--json')) {
    console.log(JSON.stringify(findings, null, 2));
  } else {
    for (const f of findings) console.error(`${f.locale}  ${f.key}  [${f.kind}] ${f.detail}`);
    const locales = Object.keys(catalogs);
    const keys = catalogs[locales[0] ?? '']?.size ?? 0;
    console.log(
      findings.length === 0
        ? `i18n: ${keys} messages in ${locales.join(' and ')}, keys and inputs match, glossary clean`
        : `i18n: ${findings.length} finding(s)`,
    );
  }
  process.exitCode = findings.length === 0 ? 0 : 1;
}
