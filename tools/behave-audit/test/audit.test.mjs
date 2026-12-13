// Tests for the behave audit: the glob matcher, the committed patterns of ui-ux-audit.json with
// hits and near misses, the counting over a file tree, the ratchet and the command line.
// Run with: node --test 'tools/**/*.test.mjs'

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import process from 'node:process';
import { describe, it } from 'node:test';
import { fileURLToPath } from 'node:url';

import { compare, compilePattern, globToRegExp, runAudit } from '../audit.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const config = JSON.parse(readFileSync(join(repo, 'ui-ux-audit.json'), 'utf8'));
const baseline = JSON.parse(readFileSync(join(repo, 'ui-ux-baseline.json'), 'utf8'));

/** Hits of one committed check in a piece of text. */
function hits(check, text) {
  return [...text.matchAll(compilePattern(config.checks[check].pattern))].map((m) => m[0]);
}

describe('globToRegExp', () => {
  it('matches the include patterns', () => {
    const re = globToRegExp('packages/*/src/**/*.{svelte,ts,js,mjs,css,html}');
    assert.ok(re.test('packages/ui/src/App.svelte'));
    assert.ok(re.test('packages/ui/src/lib/deep/x.ts'));
    assert.ok(!re.test('packages/ui/test/x.ts'));
    assert.ok(!re.test('packages/ui/src/x.json'));
    assert.ok(!re.test('e2e/src/x.ts'));
  });

  it('lets ** match no directory and many', () => {
    const re = globToRegExp('**/node_modules/**');
    assert.ok(re.test('node_modules/a/b.js'));
    assert.ok(re.test('packages/ui/node_modules/a/b.js'));
    assert.ok(!re.test('packages/ui/src/node_modules.ts'));
  });

  it('escapes regular expression characters', () => {
    assert.ok(globToRegExp('a.b+c').test('a.b+c'));
    assert.ok(!globToRegExp('a.b').test('axb'));
  });
});

describe('compilePattern', () => {
  it('turns a leading (?i) into a flag', () => {
    const re = compilePattern('(?i)abc');
    assert.equal(re.flags, 'gi');
    assert.equal(re.source, 'abc');
  });

  it('rejects inline flags elsewhere', () => {
    assert.throws(() => compilePattern('a(?i)b'));
  });
});

describe('ui-ux-audit.json', () => {
  it('has a baseline entry for every check, all zero', () => {
    for (const name of Object.keys(config.checks)) {
      assert.deepEqual(baseline[name], {}, `baseline of ${name}`);
    }
  });

  const cases = {
    nativeConfirm: {
      hit: ["if (confirm('Kurs löschen?')) {", 'window.confirm("x")', 'globalThis.confirm(x)'],
      miss: ['dialog.confirm()', 'onConfirm()', 'confirmDelete()', 'const confirmed = true'],
    },
    nativeAlert: {
      hit: ["alert('Gespeichert')", 'window.alert(1)'],
      miss: ['showAlert()', 'role="alert"', 'this.alert(x)', 'role="alertdialog"'],
    },
    nativePrompt: {
      hit: ['const name = prompt("Name?")'],
      miss: ['promptText()', 'this.prompt(x)', 'let prompt = 1'],
    },
    areYouSure: {
      hit: ['Are you sure?', 'Sind Sie sicher, dass', 'Bist du sicher?'],
      miss: ['You are sure', 'Sicherheit', 'Sicher löschen'],
    },
    okButton: {
      hit: ['<button>OK</button>', '"dialog_confirm": "OK"', "label: 'Ok'", '<button> Okay </button>'],
      miss: ['"status": "ok"', '<button>OKAY then</button>', "res.statusText === 'OK'", '"book": "x"'],
    },
    rawHtml: {
      hit: ['el.innerHTML = x', '{@html content}', 'node.insertAdjacentHTML("beforeend", s)', 'document.write(s)'],
      miss: ['el.textContent = x', 'el.innerHtml', '{content}'],
    },
    rawHexColour: {
      hit: ['color: #fff;', 'fill="#1b1f2a"', "const ink = '#2f6f6a';", 'background:#FFFFFF80'],
      miss: ['{#if open}', '{#each items as item}', '&#123;', 'href="#add"', 'this.#cache', 'id="#app"', 'url(#a)'],
    },
    fontBelow12px: {
      hit: [
        'font-size: 11px;',
        'font-size:10.5px',
        'font: 600 10px/1.2 sans-serif',
        "fontSize: '9px'",
        'font-size: 0.7rem',
        'font-size: 0.74rem',
        'font-size: .5rem',
        "ctx.font = '10px sans-serif'",
      ],
      miss: [
        'font-size: 12px',
        'font-size: 14px',
        'font-size: 112px',
        'font-size: 0.75rem',
        'font-size: 1.1rem',
        'font-size: var(--font-size-12)',
        'font-weight: 400',
        'font-family: Atkinson',
      ],
    },
    zoomBlocked: {
      hit: [
        '<meta name="viewport" content="width=device-width, user-scalable=no">',
        'maximum-scale=1',
        'maximum-scale=1.0,',
      ],
      miss: ['maximum-scale=10', 'maximum-scale=1.5', 'user-scalable=yes'],
    },
    titleTooltip: {
      hit: ['<button title="Rückgängig">', '<span class="x" title={m.undo()}>'],
      miss: ['<title>Paigares</title>', '<Dialog title="Löschen">', '<svg><title>x</title></svg>', 'document.title = x'],
    },
    uppercaseLabel: {
      hit: ['text-transform: uppercase', 'text-transform:uppercase'],
      miss: ['text-transform: none'],
    },
    glassOrGradient: {
      hit: ['backdrop-filter: blur(8px)', 'background: linear-gradient(#000, #fff)', 'repeating-linear-gradient('],
      miss: ['filter: blur(2px)', 'a gradient descent'],
    },
    rawColourFunction: {
      hit: [
        'color: rgb(0 0 0)',
        'background: rgba(0, 0, 0, 0.5)',
        'fill: hsl(200 50% 50%)',
        'border-color: oklch(70% 0.1 200)',
        'color: color-mix(in oklab, var(--ink) 50%, var(--paper))',
        "ctx.fillStyle = 'RGB(1, 2, 3)'",
        'stroke: lab(50% 40 59)',
      ],
      miss: ['color: var(--ink)', 'toRgb(x)', 'colour.rgb(x)', 'hslToHex(h)', 'label(x)', 'const rgba = 1'],
    },
    namedColour: {
      hit: [
        'color: red;',
        'background: white',
        'border: 1px solid Black',
        "fill: 'rebeccapurple'",
        'outline-color: darkslategray',
        'box-shadow: 0 0 0 2px gold',
      ],
      miss: [
        'color: var(--ink)',
        'border: 1px solid transparent',
        'color: currentColor',
        'background: url(blue.png)',
        'border-color: var(--tan)',
        'color: inherit',
        '{ colour: tone }',
        'redraw()',
      ],
    },
    rawPxLength: {
      hit: [
        'padding: 12px',
        'margin: -8px 0',
        "el.style.width = '320px'",
        'gap: 0.5px',
        'border: 2px solid var(--border)',
        'width: calc(100% - 24px)',
      ],
      miss: [
        'border: 1px solid var(--border)',
        'inset: 0px',
        '@media (max-width: 599px) {',
        '@media (min-width: 600px) and (max-width: 839px) {',
        '@container (min-width: 40px) {',
        "matchMedia('(min-width: 600px)')",
        'padding: var(--space-3)',
        'a hit area of 48 px',
        'const tile = 512;',
        'w12px',
      ],
    },
  };

  it('covers every check with examples', () => {
    assert.deepEqual(Object.keys(cases).sort(), Object.keys(config.checks).sort());
  });

  for (const [check, { hit, miss }] of Object.entries(cases)) {
    it(`${check}: finds the hits and leaves the near misses`, () => {
      for (const text of hit) assert.equal(hits(check, text).length, 1, `should hit: ${text}`);
      for (const text of miss) assert.deepEqual(hits(check, text), [], `should miss: ${text}`);
    });
  }
});

describe('runAudit and compare', () => {
  function tree(files) {
    const root = mkdtempSync(join(tmpdir(), 'behave-audit-'));
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    return root;
  }

  it('counts per check and file, and honours exclude and skip', () => {
    const root = tree({
      'packages/ui/src/App.svelte': '<button>OK</button>\n<p style="color: #fff">x</p>\n',
      'packages/ui/src/App.test.ts': "alert('only a test')",
      'packages/ui/node_modules/lib/x.js': "alert('dependency')",
      'packages/design/src/tokens.css': ':root { --paper: #fffdf8; }',
      'packages/i18n/messages/de.json': '{ "ok": "OK" }',
      'packages/ui/index.html': '<meta name="viewport" content="user-scalable=no">',
    });
    try {
      const result = runAudit(root, config);
      assert.equal(result.files, 4);
      assert.deepEqual(result.checks.okButton.files, {
        'packages/i18n/messages/de.json': 1,
        'packages/ui/src/App.svelte': 1,
      });
      assert.deepEqual(result.checks.rawHexColour.files, { 'packages/ui/src/App.svelte': 1 });
      assert.equal(result.checks.nativeAlert.total, 0);
      assert.equal(result.checks.zoomBlocked.total, 1);
      assert.equal(result.checks.okButton.hits[1].line, 1);

      const { rises, falls } = compare(result, baseline);
      assert.equal(rises.length, 4);
      assert.deepEqual(falls, []);

      const allowed = { okButton: { 'packages/ui/src/App.svelte': 2 } };
      const lowered = compare(result, allowed);
      assert.ok(lowered.falls.some((f) => f.check === 'okButton' && f.count === 1));
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('runs as a command and fails only when a count rises', () => {
    const clean = tree({ 'packages/ui/src/App.svelte': '<button>Kurs anlegen</button>\n' });
    const dirty = tree({ 'packages/ui/src/App.svelte': "<script>confirm('x')</script>\n" });
    const cli = join(here, '..', 'index.mjs');
    const args = (root) => [
      cli,
      '--root',
      root,
      '--config',
      join(repo, 'ui-ux-audit.json'),
      '--baseline',
      join(repo, 'ui-ux-baseline.json'),
    ];
    const env = { ...process.env, GITHUB_ACTIONS: 'false' };
    try {
      const ok = spawnSync(process.execPath, args(clean), { encoding: 'utf8', env });
      assert.equal(ok.status, 0, ok.stdout + ok.stderr);
      const bad = spawnSync(process.execPath, args(dirty), { encoding: 'utf8', env });
      assert.equal(bad.status, 1, bad.stdout + bad.stderr);
      assert.match(bad.stdout, /nativeConfirm in packages\/ui\/src\/App\.svelte/);
    } finally {
      rmSync(clean, { recursive: true, force: true });
      rmSync(dirty, { recursive: true, force: true });
    }
  });
});
