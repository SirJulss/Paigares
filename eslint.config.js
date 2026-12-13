// ESLint for the JavaScript workspace (packages/*, e2e). Rust has clippy.
//
// The import rules enforce the architecture (docs/design architecture §3, "Dependency rules"):
// - Only packages/api/src/tauri.ts and packages/ink/src/input/ may talk to Tauri. Everything else
//   goes through the Backend interface, so the same UI build runs in the apps and in the browser.
// - @paigares/ink imports no Svelte.
// - Nothing below @paigares/ui imports it: dependencies point downwards, as in the crates.
import js from '@eslint/js';
import { defineConfig, globalIgnores } from 'eslint/config';
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';
import ts from 'typescript-eslint';

const tauri = {
  group: ['@tauri-apps/api', '@tauri-apps/api/*', '@tauri-apps/plugin-*'],
  message:
    'Only packages/api/src/tauri.ts and packages/ink/src/input/ may import Tauri. Use the Backend from @paigares/api.',
};
const ui = {
  group: ['@paigares/ui', '@paigares/ui/*'],
  message:
    'Dependencies point downwards: @paigares/ui imports the other packages, never the reverse.',
};
const svelteImports = {
  group: ['svelte', 'svelte/*'],
  message: '@paigares/ink is framework-free: it imports no Svelte.',
};

/** The no-restricted-imports rule with exactly these groups (a later config replaces, not merges). */
const restrict = (...patterns) => ['error', { patterns }];

export default defineConfig([
  globalIgnores([
    '**/node_modules/',
    '**/dist/',
    '**/paraglide/',
    '**/.vite/',
    '**/test-results/',
    '**/playwright-report/',
    '**/blob-report/',
    'crates/',
    'target/',
    'fuzz/',
    'themes/',
    'packages/design/',
    // Spike code is a record of a measurement and never ships (docs/spikes.md).
    'spikes/',
  ]),

  js.configs.recommended,
  ...ts.configs.strict,
  ...svelte.configs.recommended,

  {
    languageOptions: {
      globals: { ...globals.browser },
    },
    rules: {
      'no-restricted-imports': restrict(tauri),
      '@typescript-eslint/consistent-type-imports': 'error',
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
      ],
    },
  },

  // Svelte components and rune modules: TypeScript inside <script lang="ts">.
  {
    files: ['**/*.svelte', '**/*.svelte.ts', '**/*.svelte.js'],
    languageOptions: {
      parserOptions: {
        parser: ts.parser,
        extraFileExtensions: ['.svelte'],
      },
    },
  },

  // Node scripts and tool configs.
  {
    files: ['*.js', '**/*.config.{js,ts,mjs}', '**/scripts/**/*.{js,mjs,ts}', 'e2e/**/*.{js,ts}'],
    languageOptions: {
      globals: { ...globals.node },
    },
  },

  // The packages below @paigares/ui must not import it.
  {
    files: ['packages/{api,ink,i18n,preview}/**'],
    rules: { 'no-restricted-imports': restrict(tauri, ui) },
  },
  {
    files: ['packages/ink/**'],
    rules: { 'no-restricted-imports': restrict(tauri, ui, svelteImports) },
  },

  // The two places that may talk to Tauri.
  {
    files: ['packages/api/src/tauri.ts'],
    rules: { 'no-restricted-imports': restrict(ui) },
  },
  {
    files: ['packages/ink/src/input/**'],
    rules: { 'no-restricted-imports': restrict(ui, svelteImports) },
  },
]);
