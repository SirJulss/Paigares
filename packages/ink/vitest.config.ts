import { defineConfig } from 'vitest/config';

// Unit tests run in Node: the input state machine, the view maths and the WASM core need no
// DOM. What needs a browser (canvases, the worker, real events) is measured by the bench
// (bench/, `pnpm --filter @paigares/ink bench`).
export default defineConfig({
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
