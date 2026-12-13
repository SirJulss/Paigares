// The budget bench of the ink engine: Chromium against the production build of bench/.
//
// Browsers: CI installs Chromium with `playwright install --with-deps chromium`. On a machine
// with its own Chromium, set PLAYWRIGHT_CHROMIUM_EXECUTABLE to its path instead.

import { defineConfig, devices } from '@playwright/test';

const chromium = process.env['PLAYWRIGHT_CHROMIUM_EXECUTABLE'];
const ci = Boolean(process.env['CI']);
const port = 4188;

export default defineConfig({
  testDir: '.',
  testMatch: '*.spec.ts',
  outputDir: './test-results',
  // Timings: one test at a time, alone on the machine.
  fullyParallel: false,
  workers: 1,
  forbidOnly: ci,
  retries: 0,
  timeout: 120_000,
  reporter: [[ci ? 'github' : 'list']],
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    viewport: { width: 1280, height: 800 },
  },
  webServer: {
    command: `pnpm exec vite build --config bench/vite.config.ts && pnpm exec vite preview --config bench/vite.config.ts`,
    cwd: '..',
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: !ci,
    timeout: 120_000,
  },
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        viewport: { width: 1280, height: 800 },
        ...(chromium ? { launchOptions: { executablePath: chromium } } : {}),
      },
    },
  ],
});
