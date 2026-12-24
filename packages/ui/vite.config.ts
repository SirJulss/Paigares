import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';
import { appIcon, bundledPackages, iconSet, preloadFonts, themeIndex } from './vite-plugins.ts';

// One build for every shell: the Tauri apps load dist/ from their own scheme, the home server
// serves it to browsers. Relative asset paths keep it independent of where it is mounted.
export default defineConfig({
  base: './',
  plugins: [svelte(), themeIndex(), iconSet(), preloadFonts(), appIcon(), bundledPackages()],
  // Each worker is a build of its own; pdf.js is only in those.
  worker: { plugins: () => [bundledPackages()] },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // WebKitGTK 2.4x (Linux), Android System WebView, WebView2 and Safari 16+ on the iPad.
    target: ['es2022', 'chrome111', 'safari16'],
    // The CSP allows fonts from 'self' only (font-src 'self'), so fonts are never inlined (KaTeX
    // brings woff and ttf next to its woff2).
    assetsInlineLimit: (file) => (/\.(woff2?|ttf)$/.test(file) ? false : undefined),
    // Every target webview preloads modules itself; the polyfill would be dead weight.
    modulePreload: { polyfill: false },
  },
  // Tauri's devUrl (crates/app/tauri.conf.json) is http://localhost:5173.
  server: { port: 5173, strictPort: true },
  preview: { port: 4173, strictPort: true },
  test: {
    include: ['src/**/*.test.ts', 'scripts/**/*.test.mjs'],
    environment: 'node',
  },
});
