// Which part of a formula's source draws a glyph of it. KaTeX does not say, so the formula is set
// once more, out of sight, with a mark of its own around every token that could draw the glyph;
// the mark that holds it names the token. A mark may change how a formula is set (an operator
// loses its limits, a command refuses it as an argument), and a wrong place is worse than none:
// only a formula drawn with the very same glyphs in the same order counts.

import katex from 'katex';
import { BASE, markSpans, trusted, type SourceSpan } from './math';

const MARK = 'pg-t';
const ours = (context: { command: string; class?: string }): boolean =>
  trusted(context) || (context.command === '\\htmlClass' && /^pg-t\d+$/.test(context.class ?? ''));

/** White space, and the zero-width space KaTeX props tables up with: nothing to point at. */
export const BLANK = /^[\s\u200b]$/u;

/** Longer than this no search runs: the field opens on a tap, and that is not to be felt. */
const LIMIT_MS = 60;

interface Token extends SourceSpan {
  text: string;
  /** Drawn with its limits above and below in display style: lost inside a mark. */
  limits: boolean;
}

const LIMITS = new Set(
  (
    'sum prod coprod bigcup bigcap bigvee bigwedge bigoplus bigotimes bigodot biguplus bigsqcup ' +
    'lim limsup liminf max min sup inf det gcd Pr injlim projlim varlimsup varliminf argmax argmin'
  )
    .split(' ')
    .map((name) => `\\${name}`),
);

/** Commands that draw no sign of their own to point at, or that no mark may stand around. */
const SILENT = new Set(
  (
    'frac dfrac tfrac cfrac binom dbinom tbinom sqrt hat bar vec tilde dot ddot dddot acute grave ' +
    'check breve mathring widehat widetilde widecheck overline underline overrightarrow ' +
    'overleftarrow overleftrightarrow underrightarrow overbrace underbrace overset underset ' +
    'stackrel substack boxed cancel bcancel xcancel sout phantom hphantom vphantom smash llap ' +
    'rlap clap limits nolimits displaystyle textstyle scriptstyle scriptscriptstyle color ' +
    'textcolor colorbox fcolorbox hspace kern mkern mskip hskip quad qquad enspace thinspace ' +
    'pmod pod bmod mod tag label hline hdashline cr newline rm bf it sf tt cal boldsymbol ' +
    'pmb operatorname operatornamewithlimits rule raisebox mathop mathbin mathrel mathord ' +
    'mathopen mathclose mathpunct mathinner xrightarrow xleftarrow strut mathstrut'
  )
    .split(' ')
    .map((name) => `\\${name}`),
);
/** What is written in their braces is a word, not one sign after the other. */
const WORDS =
  /^\\(?:text(?:bf|it|rm|sf|tt|normal|up|md)?|math(?:rm|sf|tt|it|bf|normal)|operatorname\*?)$/;
/** The next sign belongs to them: a delimiter of any size. */
const DELIMITER = /^\\(?:left|right|middle|[bB]igg?[lrm]?)$/;
const STEP =
  /\\begin\s*\{[^}]*\}(?:\s*\[[^\]]*\])?(?:\s*\{[^{}]*\})?|\\end\s*\{[^}]*\}|\\[a-zA-Z]+\*?|\\[^]|\s+|[^]/gu;
const ENV_WITH_COLUMNS = /^\\begin\s*\{(?:array|darray|subarray|alignat\*?|alignedat)\}/;
/** Signs that KaTeX sets as a sub- or superscript: `x²` is drawn as `x^2`. */
const SCRIPT = /[\u00b2\u00b3\u00b9\u2070-\u209c]/;

/** The signs, commands and words of a formula, in the order of its source. */
export function tokensOf(tex: string): Token[] {
  const out: Token[] = [];
  const add = (start: number, text: string) =>
    out.push({ start, end: start + text.length, text, limits: LIMITS.has(text) });
  // `skip`: the next sign is a delimiter's; `not`: where a `\not` waits for what it strikes out.
  let skip = false;
  let not: number | undefined;
  /** The depth of braces in which letters are words, for every open command with words. */
  const words: number[] = [];
  let armed = false;
  let depth = 0;
  STEP.lastIndex = 0;
  for (let m = STEP.exec(tex); m; m = STEP.exec(tex)) {
    let text = m[0];
    const at = m.index;
    if (/^\s/.test(text)) continue;
    if (text.startsWith('\\begin')) {
      // Only some environments have columns: the group after another one is a part of the formula.
      if (!ENV_WITH_COLUMNS.test(text)) {
        text = /^\\begin\s*\{[^}]*\}/.exec(text)?.[0] ?? text;
        STEP.lastIndex = at + text.length;
      }
      continue;
    }
    if (/^\\end\s*\{/.test(text)) continue;
    // A star belongs only to a command that has a starred form.
    if (/^\\[a-zA-Z]+\*$/.test(text) && !/^\\operatorname\*$/.test(text)) {
      text = text.slice(0, -1);
      STEP.lastIndex = at + text.length;
    }
    if (text === '{') {
      depth++;
      if (armed) words.push(depth);
      armed = false;
      continue;
    }
    if (text === '}') {
      if (words.at(-1) === depth) words.pop();
      depth--;
      continue;
    }
    armed = WORDS.test(text);
    if (armed) continue;
    if (skip) {
      skip = false;
      continue;
    }
    if (DELIMITER.test(text)) {
      skip = true;
      continue;
    }
    if (text === '\\not') {
      not = at;
      continue;
    }
    if (/^[\^_&~$%#]$/.test(text) || SILENT.has(text) || SCRIPT.test(text)) continue;
    // `\,` `\;` `\\` and the like; what is left are signs such as `\{` and `\%`.
    if (/^\\[^a-zA-Z{}|%$#&_]/u.test(text)) continue;
    if (not !== undefined) {
      add(not, tex.slice(not, at + text.length));
      not = undefined;
      continue;
    }
    if (words.length > 0 && /[\p{L}\p{M}\p{N}]/u.test(text)) {
      const word = /^[\p{L}\p{M}\p{N}]+/u.exec(tex.slice(at))?.[0] ?? text;
      STEP.lastIndex = at + word.length;
      add(at, word);
      continue;
    }
    add(at, text);
  }
  return out;
}

interface Drawn {
  /** Every glyph that is not blank, in the order of the page. */
  glyphs: string[];
  /** For each of them the token whose mark holds it. */
  marks: (number | undefined)[];
}

const ENTITY: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', '#x27': "'" };

/** The glyphs of KaTeX's HTML, read without building it. */
function read(html: string): Drawn {
  const glyphs: string[] = [];
  const marks: (number | undefined)[] = [];
  const open: (number | undefined)[] = [undefined];
  for (const m of html.matchAll(/<(\/?)[a-zA-Z]+([^>]*?)(\/?)>|([^<]+)/g)) {
    const text = m[4];
    if (text !== undefined) {
      const plain = text.replace(
        /&(amp|lt|gt|quot|#x27);/g,
        (_, name: string) => ENTITY[name] ?? '',
      );
      for (const char of plain) {
        if (BLANK.test(char)) continue;
        glyphs.push(char);
        marks.push(open.at(-1));
      }
    } else if (m[1]) open.pop();
    else if (!m[3]) {
      const mark = /class="[^"]*\bpg-t(\d+)\b/.exec(m[2] ?? '')?.[1];
      open.push(mark === undefined ? open.at(-1) : Number(mark));
    }
  }
  return { glyphs, marks };
}

function draw(tex: string, display: boolean): Drawn | undefined {
  try {
    const options = { ...BASE, output: 'html', displayMode: display, trust: ours } as const;
    return read(katex.renderToString(tex, options));
  } catch {
    return undefined;
  }
}

/** `tex` with a mark around each of `tokens`, inside the marks of its uncertain `spans`. */
function marked(
  tex: string,
  tokens: readonly Token[],
  all: readonly Token[],
  spans: readonly SourceSpan[],
  limits: boolean,
): string | undefined {
  // From the end, so the places before stay valid; the uncertain spans grow with what is in them.
  let out = tex;
  const grown = spans.map((s) => ({ ...s }));
  for (const token of [...tokens].reverse()) {
    const { start, end } = token;
    const inner = `\\htmlClass{${MARK}${all.indexOf(token)}}{${tex.slice(start, end)}}`;
    const has = /^\s*\\(?:no)?limits(?![a-zA-Z])/.test(tex.slice(end));
    // A mark is a command with arguments: only in braces it may be a script or an argument.
    const mark = !token.limits
      ? `{${inner}}`
      : has
        ? `\\mathop{${inner}}`
        : limits
          ? `\\mathop{${inner}}\\limits `
          : inner;
    out = out.slice(0, start) + mark + out.slice(end);
    const more = mark.length - (end - start);
    for (const span of grown) {
      if (span.start >= end) span.start += more;
      else if (span.start > start) return undefined;
      if (span.end >= end) span.end += more;
      else if (span.end > start) return undefined;
    }
  }
  return grown.length > 0 ? markSpans(out, grown) : out;
}

/**
 * The part of `tex` that draws its glyph number `at` (from 0, blanks not counted), where `glyphs`
 * are all glyphs as they stand on the screen, drawn with the uncertain `spans` marked. Undefined
 * when no single token draws it (a root, a fraction bar, an accent) or when it is not certain.
 */
export function locate(
  tex: string,
  display: boolean,
  glyphs: readonly string[],
  at: number,
  spans: readonly SourceSpan[] = [],
  now: () => number = () => performance.now(),
): SourceSpan | undefined {
  const char = glyphs[at];
  if (char === undefined) return undefined;
  const until = now() + LIMIT_MS;
  const same = (d: Drawn | undefined) => d?.glyphs.join('\n') === glyphs.join('\n');
  // The marks of uncertain parts are left out where they cut through a command: then the whole
  // formula is underlined (`renderMathInto`).
  const base = [spans, []].find((s) => {
    const source = s.length > 0 ? markSpans(tex, s) : tex;
    return source !== undefined && same(draw(source, display));
  });
  if (!base) return undefined;

  const all = tokensOf(tex);
  // A letter comes from itself, its word or a command that has it in its name (`\min`).
  const plain = /^[a-zA-Z0-9]$/.test(char);
  const lower = char.toLowerCase();
  const candidates = all.filter((t) =>
    plain ? t.text.toLowerCase().includes(lower) : !/^[a-zA-Z0-9]+$/.test(t.text),
  );

  /** All at once; a group whose marks change the formula is halved until the culprit is alone. */
  const search = (tokens: readonly Token[]): SourceSpan | undefined => {
    if (tokens.length === 0) return undefined;
    for (const limits of tokens.some((t) => t.limits) ? [display, !display] : [display]) {
      if (now() > until) return undefined;
      const source = marked(tex, tokens, all, base, limits);
      const drawn = source === undefined ? undefined : draw(source, display);
      if (!drawn || !same(drawn)) continue;
      const mark = drawn.marks[at];
      const token = mark === undefined ? undefined : all[mark];
      return token && { start: token.start, end: token.end };
    }
    if (tokens.length === 1) return undefined;
    const half = tokens.length >> 1;
    return search(tokens.slice(0, half)) ?? search(tokens.slice(half));
  };
  return search(candidates);
}
