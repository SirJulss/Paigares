import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  checkGlossary,
  checkParity,
  checkProject,
  flatten,
  validateGlossary,
  wordPattern,
} from '../scripts/check-i18n.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

/** A glossary with the plan's edit terms and a few style rules. */
const glossary = validateGlossary({
  terms: [
    {
      id: 'redo',
      de: 'Wiederholen',
      en: 'Redo',
      only: ['redo'],
      avoid: { de: ['Wiederherstellen'] },
    },
    { id: 'restore', de: 'Wiederherstellen', en: 'Restore', only: ['trash', 'version'] },
    { id: 'insert', de: 'Hinzufügen', en: 'Insert', avoid: { de: ['Einfügen'] } },
    { id: 'paste', de: 'Einfügen', en: 'Paste', only: ['paste'] },
    { id: 'study', de: 'Lernen', en: 'Study', avoid: { de: ['Wiederholen'], en: ['Review'] } },
  ],
  rules: [
    { locales: ['de'], words: ['Termin', 'Termine'], reason: 'name the kind' },
    { locales: ['de', 'en'], text: ['!'], reason: 'no exclamation marks' },
    { locales: ['en'], exact: ['OK'], reason: 'say what the button does' },
    {
      locales: ['en'],
      pattern: '(?<!home )(?<![\\p{L}\\p{N}])server(?![\\p{L}\\p{N}])',
      flags: 'iu',
      reason: 'home server',
    },
  ],
});

const catalogs = (de, en) => ({ de: flatten(de), en: flatten(en) });

describe('flatten', () => {
  it('reads simple, nested and complex messages with their inputs', () => {
    const catalog = flatten({
      $schema: 'ignored',
      simple: 'Stift {number}',
      nested: { title: 'Kurse' },
      count: [
        {
          declarations: ['input count', 'local countPlural = count: plural'],
          selectors: ['countPlural'],
          match: { 'countPlural=one': '{count} Kurs', 'countPlural=other': '{count} Kurse' },
        },
      ],
      formatted: '{rate: number style=percent} {#b}fett{/b}',
    });
    expect([...catalog.keys()]).toEqual(['simple', 'nested.title', 'count', 'formatted']);
    expect([...(catalog.get('simple')?.inputs ?? [])]).toEqual(['number']);
    expect(catalog.get('count')?.texts).toEqual(['{count} Kurs', '{count} Kurse']);
    expect([...(catalog.get('count')?.inputs ?? [])]).toEqual(['count']);
    expect([...(catalog.get('formatted')?.inputs ?? [])]).toEqual(['rate']);
  });
});

describe('wordPattern', () => {
  it('matches whole words with umlauts, case-insensitive', () => {
    expect(wordPattern('Übung').test('Übung 3')).toBe(true);
    expect(wordPattern('Übung').test('Übungsblatt')).toBe(false);
    expect(wordPattern('termin').test('Der Termin')).toBe(true);
    expect(wordPattern('Termin').test('Abgabetermin')).toBe(false);
  });
});

describe('checkParity', () => {
  it('passes matching catalogs', () => {
    expect(checkParity(catalogs({ a: 'Stift {n}' }, { a: 'Pen {n}' }))).toEqual([]);
  });

  it('reports a key missing in one locale', () => {
    const findings = checkParity(catalogs({ a: 'A', b: 'B' }, { a: 'A' }));
    expect(findings).toEqual([
      { kind: 'missing', locale: 'en', key: 'b', detail: 'missing here, present in de' },
    ]);
  });

  it('reports different inputs and empty texts', () => {
    const findings = checkParity(
      catalogs({ a: 'Seite {number}', b: ' ' }, { a: 'Page {n}', b: 'B' }),
    );
    expect(findings.map((f) => `${f.kind}:${f.locale}:${f.key}`)).toEqual([
      'inputs:en:a',
      'empty:de:b',
    ]);
  });
});

describe('checkGlossary', () => {
  it('allows terms in their own keys', () => {
    const findings = checkGlossary(
      catalogs(
        {
          action_edit_redo: 'Wiederholen',
          action_trash_restore: 'Wiederherstellen',
          action_edit_paste: 'Einfügen',
          action_insert: 'Hinzufügen',
        },
        {
          action_edit_redo: 'Redo',
          action_trash_restore: 'Restore',
          action_edit_paste: 'Paste',
          action_insert: 'Insert',
        },
      ),
      glossary,
    );
    expect(findings).toEqual([]);
  });

  it('reports Wiederherstellen for redo, Einfügen for +, and Wiederholen for studying', () => {
    const findings = checkGlossary(
      catalogs(
        {
          action_edit_redo: 'Wiederherstellen',
          action_insert: 'Einfügen',
          study_start: 'Karten wiederholen',
        },
        { action_edit_redo: 'Redo', action_insert: 'Insert', study_start: 'Review cards' },
      ),
      glossary,
    );
    expect(findings.map((f) => `${f.kind}:${f.locale}:${f.key}`).sort()).toEqual([
      'avoid:de:action_edit_redo',
      'avoid:de:action_insert',
      'avoid:de:study_start',
      'avoid:en:study_start',
      'only:de:action_edit_redo',
      'only:de:action_insert',
      'only:de:study_start',
    ]);
  });

  it('applies the style rules', () => {
    const findings = checkGlossary(
      catalogs(
        { a: 'Nächster Termin', b: 'Gespeichert!', c: 'Mit Heimserver verbinden' },
        { a: 'Next lecture', b: 'OK', c: 'Connect to the server' },
      ),
      glossary,
    );
    expect(findings.map((f) => `${f.locale}:${f.key}`).sort()).toEqual([
      'de:a',
      'de:b',
      'en:b',
      'en:c',
    ]);
  });

  it('keeps home server', () => {
    const findings = checkGlossary(catalogs({}, { c: 'Connect home server' }), glossary);
    expect(findings).toEqual([]);
  });
});

describe('the real messages', () => {
  it('have no findings', () => {
    const { catalogs: real, findings } = checkProject(root);
    expect(findings).toEqual([]);
    expect(real.de?.size).toBeGreaterThan(50);
    expect(real.de?.size).toBe(real.en?.size);
  });

  it('use the plan’s terms for the Bibliothek empty state', () => {
    const { catalogs: real } = checkProject(root);
    expect(real.de?.get('library_empty_title')?.texts).toEqual(['Noch keine Kurse']);
    expect(real.en?.get('library_empty_title')?.texts).toEqual(['No courses yet']);
    expect(real.de?.get('action_course_create')?.texts).toEqual(['Kurs anlegen']);
    expect(real.de?.get('action_edit_redo')?.texts).toEqual(['Wiederholen']);
    expect(real.de?.get('action_insert')?.texts).toEqual(['Hinzufügen']);
  });
});
