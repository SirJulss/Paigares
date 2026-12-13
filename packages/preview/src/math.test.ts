import { describe, expect, it } from 'vitest';
import { parses, renderMath } from './math';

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
