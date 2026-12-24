import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { bundledPackages, packageOfModule } from '../vite-plugins.ts';

const dir = mkdtempSync(join(tmpdir(), 'paigares-bundled-'));
afterAll(() => rmSync(dir, { recursive: true }));

describe('packageOfModule', () => {
  it('finds the innermost package, with its scope', () => {
    const pnpm = '/r/node_modules/.pnpm/svelte@5.0.0/node_modules';
    expect(packageOfModule(`${pnpm}/svelte/src/index.js`)).toBe('svelte');
    expect(packageOfModule(`${pnpm}/@noble/hashes/blake3.js?v=1`)).toBe('@noble/hashes');
    expect(packageOfModule('C:\\r\\node_modules\\clsx\\dist\\clsx.mjs')).toBe('clsx');
  });

  it('counts the helpers of the build tools and leaves out our own modules', () => {
    expect(packageOfModule('\0vite/preload-helper.js')).toBe('vite');
    expect(packageOfModule('\0virtual:paigares/icons')).toBe(null);
    expect(packageOfModule('/r/packages/ui/src/main.ts')).toBe(null);
  });
});

describe('bundledPackages', () => {
  const list = join(dir, 'npm.json');
  writeFileSync(list, JSON.stringify({ bundled: { katex: 'formulas' } }));

  /** Runs the hook over some modules and assets; returns the error or null. */
  function build(modules, assets = []) {
    const context = {
      getModuleIds: () => modules,
      error: (message) => {
        throw new Error(message);
      },
    };
    const bundle = Object.fromEntries(
      assets.map((file) => [file, { type: 'asset', originalFileNames: [file] }]),
    );
    try {
      bundledPackages(list).generateBundle.call(context, {}, bundle);
      return null;
    } catch (error) {
      return error.message;
    }
  }

  it('passes when the list names every package', () => {
    expect(build(['/r/node_modules/katex/dist/katex.mjs', '/r/src/main.ts'])).toBe(null);
  });

  it('names the packages that are missing, also those that only bring a font', () => {
    const font = '../../node_modules/@fontsource-variable/inter/files/inter.woff2';
    const message = build(['/r/node_modules/clsx/clsx.mjs'], [font]);
    expect(message).toContain('@fontsource-variable/inter, clsx');
    expect(message).toContain('cargo xtask licenses');
  });
});
