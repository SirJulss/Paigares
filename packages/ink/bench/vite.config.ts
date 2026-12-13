import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

// The bench is built like the app (minified, workers as modules) and served by `vite preview`,
// so the numbers are those of production code.
export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: ['es2022', 'chrome111', 'safari16'],
    modulePreload: { polyfill: false },
  },
  worker: { format: 'es' },
  preview: { port: 4188, strictPort: true, host: '127.0.0.1' },
});
