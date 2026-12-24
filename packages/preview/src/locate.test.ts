import { describe, expect, it } from 'vitest';
import { BLANK, locate } from './locate';
import { renderMath, type SourceSpan } from './math';

/** The glyphs of a formula as they stand on the screen, without blanks. */
function drawn(tex: string, display = true): string[] {
  const r = renderMath(tex, display);
  if (!r.ok) throw new Error(r.error);
  const html = r.html.slice(r.html.indexOf('katex-html')).replace(/^[^>]*>/, '');
  const text = html
    .replace(/<[^>]+>/g, '')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&#x27;/g, "'");
  return [...text].filter((c) => !BLANK.test(c));
}

/** What a tap on the glyph `char`, the `nth` of its kind, selects. */
function tap(tex: string, char: string, nth = 0, display = true): string | undefined {
  const glyphs = drawn(tex, display);
  let at = -1;
  for (let i = 0; i <= nth; i++) at = glyphs.indexOf(char, at + 1);
  if (at < 0) throw new Error(`no ${char} in ${glyphs.join('')}`);
  const span = locate(tex, display, glyphs, at, [], () => 0);
  return (
    span && `${tex.slice(0, span.start)}[${tex.slice(span.start, span.end)}]${tex.slice(span.end)}`
  );
}

describe('locate', () => {
  it('finds signs in fractions, sums, scripts and behind commands', () => {
    const tex = '\\hat{\\delta}(q_0, w) = \\sum_{i=1}^{n} \\frac{q_i}{2} \\le 10 - \\delta(q, w)';
    expect(tap(tex, 'q', 1)).toContain('\\frac{[q]_i}');
    expect(tap(tex, 'δ', 0)).toContain('\\hat{[\\delta]}');
    expect(tap(tex, 'δ', 1)).toContain('- [\\delta](q, w)');
    expect(tap(tex, '∑')).toContain('[\\sum]_{i=1}');
    expect(tap(tex, 'i', 0)).toContain('_{[i]=1}');
    expect(tap(tex, '≤')).toContain('[\\le]');
    expect(tap(tex, 'w', 1)).toContain('(q, [w])');
  });

  it('tells the letters of an operator from those of its limits', () => {
    expect(tap('\\min_{i} a_i', 'i', 0)).toBe('\\min_{[i]} a_i');
    expect(tap('\\min_{i} a_i', 'i', 1)).toBe('[\\min]_{i} a_i');
    expect(tap('\\inf_{n} f(n)', 'n', 1)).toBe('[\\inf]_{n} f(n)');
    expect(tap('\\sum\\limits_{i=1}^{n} i', '∑')).toBe('[\\sum]\\limits_{i=1}^{n} i');
    expect(tap('\\min_{i} a_i', 'm', 0, false)).toBe('[\\min]_{i} a_i');
  });

  it('counts in the formula as it was drawn, with its uncertain parts marked', () => {
    // Marked, the operator loses its limits: "min" now stands before the "i" below it.
    const tex = '\\min_{i} a_i';
    const spans: SourceSpan[] = [{ start: 0, end: 4 }];
    const at = (i: number) => locate(tex, true, [...'miniai'], i, spans, () => 0);
    expect(at(1)).toEqual({ start: 0, end: 4 });
    expect(at(3)).toEqual({ start: 6, end: 7 });
    expect(at(5)).toEqual({ start: 11, end: 12 });
  });

  it('finds an argument or a script without braces', () => {
    expect(tap('\\hat\\delta + \\bar x', 'δ')).toBe('\\hat[\\delta] + \\bar x');
    expect(tap('\\hat\\delta + \\bar x', 'x')).toBe('\\hat\\delta + \\bar [x]');
    expect(tap('\\frac12 + x^2', '1')).toBe('\\frac[1]2 + x^2');
    expect(tap('\\frac12 + x^2', '2', 1)).toBe('\\frac12 + x^[2]');
    expect(tap('f: \\mathbb N \\to \\mathbb R', 'R')).toBe('f: \\mathbb N \\to \\mathbb [R]');
  });

  it('takes a word as one', () => {
    expect(tap('x \\text{ falls gerade}', 'g')).toBe('x \\text{ falls [gerade]}');
    expect(tap('\\operatorname{ggT}(a, g)', 'T')).toBe('\\operatorname{[ggT]}(a, g)');
    expect(tap('\\mathrm{NEA} = A', 'A', 0)).toBe('\\mathrm{[NEA]} = A');
    expect(tap('\\mathrm{NEA} = A', 'A', 1)).toBe('\\mathrm{NEA} = [A]');
  });

  it('finds the cells of a matrix and of aligned rows', () => {
    const tex = 'M = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}';
    expect(tap(tex, 'c')).toContain('\\\\ [c] & d');
    expect(tap(tex, 'a')).toContain('} [a] & b');
    const rows = '\\begin{aligned} x &= 1 \\\\[2pt] y &= x \\end{aligned}';
    expect(tap(rows, 'x', 1)).toContain('&= [x]');
    expect(tap('\\begin{array}{c|c} c & l \\end{array}', 'c')).toContain('{c|c} [c] &');
    expect(tap('f = \\begin{cases} 1 & x < 0 \\\\ 0 & x \\ge 0 \\end{cases}', '<')).toContain(
      '[<]',
    );
  });

  it('says nothing where no sign of the source stands, or a neighbour would be taken', () => {
    expect(tap('\\hat{a}', '^')).toBeUndefined();
    expect(locate('a + b', true, [...'a+c'], 0)).toBeUndefined();
    expect(locate('a + b', true, [...'a+b'], 7)).toBeUndefined();
    expect(locate('\\frac{a', true, ['a'], 0)).toBeUndefined();
  });

  it('never points at a wrong letter: what is selected has the letter that was tapped', () => {
    const formulas = [
      "f'(x) = \\lim_{h \\to 0} \\frac{f(x + h) - f(x)}{h}",
      '\\left( \\frac{a}{b} \\right)^{n} \\cdot \\left\\{ x \\in \\mathbb{N} \\mid x > n \\right\\}',
      'a \\equiv b \\pmod{n} \\land n \\not= 0 \\Rightarrow \\sqrt[3]{x + 1} \\neq n',
      '\\int_{0}^{\\pi} \\sin(x)\\,dx = \\left. -\\cos x \\right|_{0}^{\\pi}',
      '\\max_{x \\in X} \\sup_{s} \\underbrace{x + s}_{\\text{groß genug}} \\ne \\overline{A \\cup B}',
      '\\bigcup_{i \\in I} A_i \\subseteq \\prod_{i=1}^{n} B_i \\quad \\forall i, \\exists j: i < j',
      '\\color{blue} x + \\textcolor{red}{y} \\& z \\% \\_',
    ];
    let found = 0;
    let all = 0;
    for (const tex of formulas) {
      for (const display of [true, false]) {
        const glyphs = drawn(tex, display);
        glyphs.forEach((char, at) => {
          all++;
          const span = locate(tex, display, glyphs, at, [], () => 0);
          if (!span) return;
          found++;
          if (/[a-zA-Z0-9]/.test(char)) {
            expect(tex.slice(span.start, span.end), `${char} (${at}) in ${tex}`).toContain(char);
          }
        });
      }
    }
    // Delimiters of \left, accents and the like have none; nearly everything else has.
    expect(found / all).toBeGreaterThan(0.85);
  });

  it('stays quick with a long formula, and gives up rather than hold up the field', () => {
    const row =
      '\\hat{\\delta}(q_i, w) &= \\left\\{ p \\in Q \\mid \\exists r \\in \\bigcup_{k=1}^{n} R_k \\right\\}';
    const tex = `\\begin{aligned} ${Array(10).fill(row).join(' \\\\ ')} \\end{aligned}`;
    const glyphs = drawn(tex);
    const last = glyphs.lastIndexOf('⋃');
    const span = locate(tex, true, glyphs, last, [], () => 0);
    expect(span?.start).toBe(tex.lastIndexOf('\\bigcup'));
    let calls = 0;
    expect(locate(tex, true, glyphs, last, [], () => (calls++ ? 1e6 : 0))).toBeUndefined();
  });
});
