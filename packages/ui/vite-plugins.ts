// Build-time helpers for the UI. They run in Node while Vite builds; nothing here ships.

import { readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

/** The app icon of the Tauri shell (crates/app/icons), the one source of the mark. */
const APP_ICON = fileURLToPath(new URL('../../crates/app/icons/64x64.png', import.meta.url));

/**
 * Serves the app icon as `favicon.png` in development and emits it next to index.html in the
 * build, so browsers show the same mark as the apps without a second copy in the repository.
 */
export function appIcon(file = APP_ICON): Plugin {
  return {
    name: 'paigares:app-icon',
    configureServer(server) {
      server.middlewares.use('/favicon.png', (_req, res, next) => {
        readFile(file).then((png) => {
          res.setHeader('Content-Type', 'image/png');
          res.end(png);
        }, next);
      });
    },
    async generateBundle() {
      this.emitFile({ type: 'asset', fileName: 'favicon.png', source: await readFile(file) });
    },
  };
}

/** The virtual module with the theme list: ids, names, tones; no colours (those are in CSS). */
export const THEME_INDEX = 'virtual:paigares/themes';

interface Variant {
  id: string;
  family: string;
  name: { de: string; en: string };
  tone: 'light' | 'dark';
  adjusted: boolean;
  /** Opacity per highlighter colour; the colours themselves are CSS tokens. */
  highlighterAlpha?: Record<string, number>;
}

interface VariantData extends Variant {
  highlighters?: Record<string, { alpha?: number }>;
}

/** The house theme alone, used when @paigares/design has not generated its files yet. */
const FALLBACK = {
  defaults: { light: 'paigares-light', dark: 'paigares-dark' },
  variants: [
    {
      id: 'paigares-light',
      family: 'paigares',
      name: { de: 'Paigares Hell', en: 'Paigares Light' },
      tone: 'light',
      adjusted: false,
    },
    {
      id: 'paigares-dark',
      family: 'paigares',
      name: { de: 'Paigares Dunkel', en: 'Paigares Dark' },
      tone: 'dark',
      adjusted: false,
    },
  ] satisfies Variant[],
};

/** Reduces themes.json (about 100 KB of colours) to what the UI needs at runtime (about 2 KB). */
export function indexOfThemes(data: {
  default: { light: string; dark: string };
  variants: VariantData[];
}) {
  return {
    defaults: { light: data.default.light, dark: data.default.dark },
    variants: data.variants.map(({ id, family, name, tone, adjusted, highlighters }) => ({
      id,
      family,
      name,
      tone,
      adjusted,
      highlighterAlpha: Object.fromEntries(
        Object.entries(highlighters ?? {}).map(([colour, h]) => [colour, h.alpha ?? 0.35]),
      ),
    })),
  };
}

/**
 * Serves `virtual:paigares/themes` from @paigares/design/themes.json, which `cargo xtask themes`
 * generates. The colours themselves come from themes.css: switching a theme sets one attribute.
 */
export function themeIndex(): Plugin {
  const resolved = `\0${THEME_INDEX}`;
  return {
    name: 'paigares:theme-index',
    resolveId(id) {
      return id === THEME_INDEX ? resolved : null;
    },
    async load(id) {
      if (id !== resolved) return null;
      let file: string;
      try {
        file = createRequire(import.meta.url).resolve('@paigares/design/themes.json');
      } catch {
        this.warn(
          '@paigares/design/themes.json is missing (run cargo xtask themes); only the house theme is listed',
        );
        return `export default ${JSON.stringify(FALLBACK)};`;
      }
      this.addWatchFile(file);
      const data = JSON.parse(await readFile(file, 'utf8'));
      return `export default ${JSON.stringify(indexOfThemes(data))};`;
    },
  };
}

/**
 * Preloads the Latin cut of the UI font, so text does not change font after the first paint
 * (ux-design §8.9: "preloaded"). Latin Extended loads only when a page needs it.
 */
export function preloadFonts(
  pattern = /atkinson-hyperlegible-next-latin-wght-normal-[\w-]+\.woff2$/,
): Plugin {
  return {
    name: 'paigares:preload-fonts',
    apply: 'build',
    transformIndexHtml: {
      order: 'post',
      handler(_html, ctx) {
        return Object.keys(ctx.bundle ?? {})
          .filter((file) => pattern.test(file))
          .map((file) => ({
            tag: 'link',
            attrs: {
              rel: 'preload',
              href: `./${file}`,
              as: 'font',
              type: 'font/woff2',
              crossorigin: true,
            },
            injectTo: 'head' as const,
          }));
      },
    },
  };
}

/** The virtual module with the icon shapes: `{ name: [[tag, attributes], …] }`. */
export const ICON_SET = 'virtual:paigares/icons';

/** The child elements of a Lucide SVG file as `[tag, attributes]` pairs. */
export function shapesOfSvg(svg: string): [string, Record<string, string>][] {
  const body = svg.slice(svg.indexOf('>', svg.indexOf('<svg')) + 1, svg.lastIndexOf('</svg>'));
  const shapes: [string, Record<string, string>][] = [];
  for (const element of body.matchAll(/<([a-z]+)\b([^>]*?)\/?>/g)) {
    const attributes: Record<string, string> = {};
    for (const [, name, value] of (element[2] ?? '').matchAll(
      /([a-zA-Z][a-zA-Z0-9:-]*)="([^"]*)"/g,
    )) {
      attributes[name as string] = value as string;
    }
    shapes.push([element[1] as string, attributes]);
  }
  return shapes;
}

/**
 * Serves `virtual:paigares/icons`: the shapes of every icon named in src/actions/icons.ts, read
 * from lucide-static 1.91.0 (ISC). Components draw them as SVG elements, so no markup string is
 * ever parsed at runtime and only the listed icons ship.
 */
export function iconSet(
  list = fileURLToPath(new URL('./src/actions/icons.ts', import.meta.url)),
): Plugin {
  const resolved = `\0${ICON_SET}`;
  return {
    name: 'paigares:icon-set',
    resolveId(id) {
      return id === ICON_SET ? resolved : null;
    },
    async load(id) {
      if (id !== resolved) return null;
      this.addWatchFile(list);
      const source = await readFile(list, 'utf8');
      const array = source.slice(source.indexOf('['), source.indexOf(']'));
      const names = [...array.matchAll(/'([a-z0-9-]+)'/g)].map((match) => match[1] as string);
      const require = createRequire(import.meta.url);
      const icons: Record<string, [string, Record<string, string>][]> = {};
      for (const name of names) {
        const file = require.resolve(`lucide-static/icons/${name}.svg`);
        icons[name] = shapesOfSvg(await readFile(file, 'utf8'));
      }
      return `export default ${JSON.stringify(icons)};`;
    },
  };
}

/** The npm packages whose code ends up in the UI, hand-written; `cargo xtask licenses` reads it. */
const BUNDLED_PACKAGES = fileURLToPath(new URL('../../licenses/npm.json', import.meta.url));

/**
 * The npm package a module of the build belongs to, or null for our own modules. Vite and Rolldown
 * add small helpers of their own under virtual ids; those count as their package.
 */
export function packageOfModule(id: string): string | null {
  const helper = /^\0(vite|rolldown)\//.exec(id);
  if (helper) return helper[1] as string;
  const path = id.replaceAll('\\', '/');
  const last = path.lastIndexOf('/node_modules/');
  if (last < 0) return null;
  const [scope, name] = path.slice(last + '/node_modules/'.length).split('/');
  return scope?.startsWith('@') ? `${scope}/${name}` : (scope ?? null);
}

/**
 * Fails the build when a package ends up in it that licenses/npm.json does not name: its licence
 * asks for a notice in every copy, and THIRD_PARTY_NOTICES.md gets the names from that file. The
 * module graph is the measure, so a package whose code is dropped again still counts; fonts and
 * other files of a stylesheet are no modules and come from the list of assets.
 */
export function bundledPackages(file = BUNDLED_PACKAGES): Plugin {
  return {
    name: 'paigares:bundled-packages',
    apply: 'build',
    generateBundle(_options, bundle) {
      const { bundled } = JSON.parse(readFileSync(file, 'utf8')) as {
        bundled: Record<string, string>;
      };
      const missing = new Set<string>();
      const files = Object.values(bundle).flatMap((output) =>
        output.type === 'asset' ? output.originalFileNames : output.moduleIds,
      );
      for (const id of [...this.getModuleIds(), ...files]) {
        const name = packageOfModule(id);
        if (name !== null && !(name in bundled)) missing.add(name);
      }
      if (missing.size > 0) {
        this.error(
          `licenses/npm.json does not name ${[...missing].sort().join(', ')}, which this build ` +
            'bundles. Add it there and run cargo xtask licenses.',
        );
      }
    },
  };
}
