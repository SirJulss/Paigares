import { describe, expect, it } from 'vitest';
import { boundary, checkSource, markSpans, parses, renderMath, splitInline, trusted } from './math';

describe('renderMath', () => {
  it('renders a reading with MathML for screen readers', () => {
    const r = renderMath('\\delta(q, a) = p');
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.html).toContain('class="katex"');
      expect(r.html).toContain('<math');
      expect(r.html).toContain('δ');
    }
  });

  it('renders display formulas in display mode', () => {
    const r = renderMath('\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}', true);
    expect(r.ok && r.html.includes('katex-display')).toBe(true);
  });

  it('reports a formula KaTeX cannot parse instead of drawing it', () => {
    const r = renderMath('\\frac{1}{');
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error.length).toBeGreaterThan(0);
    expect(parses('\\frac{1}{')).toBe(false);
    expect(parses('x^2')).toBe(true);
  });

  it('never makes links or images from a reading', () => {
    // Untrusted commands come out as their name in KaTeX's error colour; the source stays only
    // as text in the MathML annotation.
    for (const tex of [
      '\\href{javascript:alert(1)}{x}',
      '\\url{https://example.org}',
      '\\includegraphics{x.png}',
    ]) {
      const r = renderMath(tex);
      expect(r.ok).toBe(true);
      const html = r.ok ? r.html : '';
      expect(html).not.toMatch(/<a[\s>]/);
      expect(html).not.toContain('href=');
      expect(html).not.toContain('<img');
    }
  });

  it('keeps macros from one formula out of the next', () => {
    renderMath('\\gdef\\leak{1}');
    expect(parses('\\leak')).toBe(false);
  });
});

describe('markSpans', () => {
  it('wraps each uncertain span in the one trusted class', () => {
    expect(markSpans('\\delta(q_0, 3) = q_0', [{ start: 12, end: 13 }])).toBe(
      '\\delta(q_0, \\htmlClass{pg-unsure}{3}) = q_0',
    );
  });

  it('marks a superscript and a subscript', () => {
    // KaTeX takes no command with arguments as a bare superscript, so the mark went missing.
    const star = markSpans('\\Sigma^* \\mid x_3', [
      { start: 7, end: 8 },
      { start: 16, end: 17 },
    ]);
    expect(star).toBe('\\Sigma^{\\htmlClass{pg-unsure}{*}} \\mid x_{\\htmlClass{pg-unsure}{3}}');
    expect(markSpans('a\\_b', [{ start: 3, end: 4 }])).toBe('a\\_\\htmlClass{pg-unsure}{b}');
  });

  it('refuses spans that overlap, are empty or run past the text', () => {
    expect(markSpans('abc', [{ start: 1, end: 1 }])).toBeUndefined();
    expect(
      markSpans('abcd', [
        { start: 0, end: 2 },
        { start: 1, end: 3 },
      ]),
    ).toBeUndefined();
    expect(markSpans('ab', [{ start: 1, end: 5 }])).toBeUndefined();
  });

  // Review of #63: a mark right after a backslash turned `\\alpha` into a line break and text.
  it('never marks inside a command or right after an escaping backslash', () => {
    expect(markSpans('\\alpha + 1', [{ start: 1, end: 6 }])).toBeUndefined();
    expect(markSpans('\\alpha + 1', [{ start: 0, end: 3 }])).toBeUndefined();
    expect(markSpans('\\alpha + 1', [{ start: 0, end: 6 }])).toBe(
      '\\htmlClass{pg-unsure}{\\alpha} + 1',
    );
    expect(markSpans('ab + 1', [{ start: 1, end: 2 }])).toBe('a\\htmlClass{pg-unsure}{b} + 1');
    expect(boundary('\\\\x', 2)).toBe(true);
    expect(boundary('\\{x', 1)).toBe(false);
  });

  it('keeps every other trusted command out of a marked formula', () => {
    // The trust function allows the panel's class only; a reading cannot add a link with it.
    const marked = markSpans('\\href{javascript:alert(1)}{x} + y', [{ start: 32, end: 33 }]);
    expect(marked).toContain('\\htmlClass{pg-unsure}{y}');
    expect(trusted({ command: '\\htmlClass', class: 'pg-unsure' })).toBe(true);
    expect(trusted({ command: '\\htmlClass', class: 'other' })).toBe(false);
    expect(trusted({ command: '\\href' })).toBe(false);
    expect(trusted({ command: '\\includegraphics' })).toBe(false);
  });
});

describe('checkSource', () => {
  it('names a missing closing brace with its line', () => {
    expect(checkSource('\\frac{n(n+1)}{2', 'math')).toMatchObject({ kind: 'unclosed', line: 1 });
    expect(checkSource('a = b \\\\\n\\frac{1}{2', 'math')).toMatchObject({
      kind: 'unclosed',
      line: 2,
    });
  });

  it('tells an extra brace, an unknown command and a missing \\right apart', () => {
    expect(checkSource('x}', 'math')?.kind).toBe('extra_brace');
    expect(checkSource('\\foo x', 'math')).toMatchObject({
      kind: 'unknown_command',
      name: '\\foo',
    });
    expect(checkSource('\\left( x', 'math')?.kind).toBe('missing_right');
    expect(checkSource('x_', 'math')?.kind).toBe('missing_group');
    expect(checkSource('\\begin{foo}x\\end{foo}', 'math')).toMatchObject({
      kind: 'unknown_environment',
      name: 'foo',
    });
  });

  // Review of #63: the field refused `\\tag`, which the display preview drew.
  it('checks a formula block in display mode, as it is drawn', () => {
    expect(checkSource('a^2 + b^2 = c^2 \\tag{1}', 'math')).toBeUndefined();
    expect(checkSource('a^2 + b^2 = c^2 \\tag{1}', 'math', false)).toBeDefined();
  });

  it('accepts what KaTeX parses', () => {
    expect(checkSource('\\delta(q_0, \\varepsilon) = q_0', 'math')).toBeUndefined();
    expect(checkSource('Ein DEA ist ein Tupel $M = (Q, \\Sigma)$.', 'text')).toBeUndefined();
  });

  it('checks the inline formulas of a text block and counts lines in the whole text', () => {
    expect(checkSource('Erste Zeile\nmit $\\frac{1}{$ Rest', 'text')).toMatchObject({
      kind: 'unclosed',
      line: 2,
    });
    expect(checkSource('Ein $x offenes Dollar', 'text')?.kind).toBe('unclosed_dollar');
  });
});

describe('what no reading may do (review of 23 December 2026)', () => {
  it('refuses a source that shows nothing', () => {
    for (const source of ['', '  \n']) {
      for (const kind of ['math', 'text', 'code'] as const) {
        expect(checkSource(source, kind)?.kind, `${kind} ${JSON.stringify(source)}`).toBe('empty');
      }
    }
    expect(checkSource('$$', 'text')?.kind).toBe('empty');
    expect(checkSource(' $ $ ', 'text')?.kind).toBe('empty');
  });

  it('takes a dollar sign in code as it is', () => {
    expect(checkSource('for f in *; do\n  echo $f\ndone', 'code')).toBeUndefined();
    expect(checkSource('for f in *; do\n  echo $f\ndone', 'text')?.kind).toBe('unclosed_dollar');
  });

  it('reports a nesting KaTeX cannot take instead of throwing', () => {
    const deep = '{'.repeat(20_000) + 'x' + '}'.repeat(20_000);
    expect(renderMath(deep).ok).toBe(false);
    expect(checkSource(deep, 'math')?.kind).toBe('other');
  });

  it('says where the source breaks, for the caret', () => {
    expect(checkSource('Text $\\foo$', 'text')).toMatchObject({
      kind: 'unknown_command',
      position: 6,
    });
    expect(checkSource('Ein $x offen', 'text')).toMatchObject({ position: 4 });
  });
});

describe('splitInline', () => {
  it('splits text and formulas with their offsets, and keeps an escaped dollar as text', () => {
    expect(splitInline('a $x$ b')).toEqual([
      { math: false, text: 'a ', at: 0 },
      { math: true, text: 'x', at: 3 },
      { math: false, text: ' b', at: 5 },
    ]);
    expect(splitInline('5 \\$ und $y$')).toEqual([
      { math: false, text: '5 \\$ und ', at: 0 },
      { math: true, text: 'y', at: 10 },
    ]);
    expect(splitInline('$x')).toBeUndefined();
  });
});
