// A shadow list (`box-shadow: a, b`) is invalid as a whole when one of its members is `none`, and
// the browser then drops the declaration, so neither shadow shows. The themes set elevation
// tokens to none where they do not apply (light themes --edge-highlight, dark themes --shadow-1 to
// --shadow-3; ux-design-system §8.10), so `var(--shadow-2), var(--edge-highlight)` was invalid in
// every theme. This test reads every box-shadow in the UI's styles and fails on a list with a
// member that is none in any theme. A surface that needs both puts the highlight on its own layer,
// an ::after (ConfirmDialog.svelte).

import json from '@paigares/design/themes.json';
import { expect, test } from 'vitest';

/** Lists that loop 2 of the editor bar fixes on its own branch; remove each once it is fixed. */
const PENDING = new Set([
  'components/Floating.svelte .floating',
  'screens/Editor.svelte .selection',
]);

const sources = import.meta.glob<string>(['../**/*.svelte', '../**/*.css'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** Theme ids per token that is none there. */
const noneIn = new Map<string, string[]>();
for (const variant of json.variants) {
  for (const [name, value] of Object.entries(variant.tokens)) {
    if (value.trim() !== 'none') continue;
    noneIn.set(name, [...(noneIn.get(name) ?? []), variant.id]);
  }
}

/** The CSS of a file: the <style> blocks of a component, all of a stylesheet; no comments. */
function cssOf(path: string, text: string): string {
  const css = path.endsWith('.svelte')
    ? [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n')
    : text;
  return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

/** Each box-shadow declaration with the selector of its rule. */
function* boxShadows(css: string): Generator<{ selector: string; value: string }> {
  const selectors: string[] = [];
  let start = 0;
  for (let i = 0; i < css.length; i++) {
    const c = css[i];
    if (c === '{') {
      selectors.push(css.slice(start, i).trim());
      start = i + 1;
    } else if (c === '}' || c === ';') {
      const declaration = css.slice(start, i).trim();
      const m = /^box-shadow\s*:\s*([\s\S]+)$/.exec(declaration);
      if (m?.[1]) yield { selector: selectors.at(-1) ?? '', value: m[1].trim() };
      if (c === '}') selectors.pop();
      start = i + 1;
    }
  }
}

/** Splits a value at the commas outside parentheses. */
function members(value: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < value.length; i++) {
    if (value[i] === '(') depth++;
    else if (value[i] === ')') depth--;
    else if (value[i] === ',' && depth === 0) {
      parts.push(value.slice(start, i).trim());
      start = i + 1;
    }
  }
  parts.push(value.slice(start).trim());
  return parts;
}

test('the guard reads the styles and knows the elevation tokens', () => {
  expect(Object.keys(sources).length).toBeGreaterThan(10);
  expect(noneIn.get('edge-highlight')).toContain('paigares-light');
  expect(noneIn.get('shadow-2')).toContain('paigares-dark');
});

test('no box-shadow list has a member that is none in some theme', () => {
  const invalid: string[] = [];
  const pendingSeen = new Set<string>();
  for (const [path, text] of Object.entries(sources)) {
    const file = path.replace(/^\.\.\//, '');
    for (const { selector, value } of boxShadows(cssOf(path, text))) {
      const parts = members(value);
      if (parts.length < 2) continue;
      for (const part of parts) {
        const token = /^var\(\s*--([a-z0-9-]+)\s*\)$/.exec(part)?.[1];
        const themes = token ? noneIn.get(token) : undefined;
        if (!themes) continue;
        const key = `${file} ${selector}`;
        if (PENDING.has(key)) {
          pendingSeen.add(key);
          continue;
        }
        invalid.push(`${key}: ${value} (--${token} is none in ${themes.join(', ')})`);
      }
    }
  }
  expect(invalid).toEqual([]);
  // A fixed list leaves PENDING, so the exception cannot hide a new one.
  expect([...PENDING].filter((key) => !pendingSeen.has(key))).toEqual([]);
});
