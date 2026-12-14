// Playwright for the UI in Chromium and WebKit (WebKit stands in for Safari on the iPad and is
// the engine family of the Linux app). The tests run against the production build, served by
// `vite preview`.
//
// Browsers: CI installs them with `playwright install --with-deps chromium webkit`. On a machine
// with its own Chromium, set PLAYWRIGHT_CHROMIUM_EXECUTABLE to its path instead.

import { defineConfig, devices } from '@playwright/test';

const chromium = process.env['PLAYWRIGHT_CHROMIUM_EXECUTABLE'];
const ci = Boolean(process.env['CI']);
const port = 4173;

export default defineConfig({
  testDir: './tests',
  outputDir: './test-results',
  fullyParallel: true,
  forbidOnly: ci,
  retries: ci ? 1 : 0,
  reporter: [
    [ci ? 'github' : 'list'],
    ['html', { outputFolder: 'playwright-report', open: 'never' }],
  ],
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    trace: 'retain-on-failure',
  },
  webServer: {
    command: `pnpm --filter @paigares/ui build && pnpm --filter @paigares/ui exec vite preview --host 127.0.0.1 --port ${port} --strictPort --bypass-lock`,
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: !ci,
    timeout: 120_000,
  },
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        ...(chromium ? { launchOptions: { executablePath: chromium } } : {}),
      },
    },
    {
      name: 'webkit',
      use: { ...devices['Desktop Safari'] },
    },
  ],
});
