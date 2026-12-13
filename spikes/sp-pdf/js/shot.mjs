// Renders a local SVG or HTML file to PNG with headless Chromium (playwright-core, browsers from
// /opt/pw-browsers). SVGs are wrapped in an HTML page. Usage: node shot.mjs <in> <out.png> [scale] [width]
import { chromium } from 'playwright-core';
import path from 'node:path';
const [inp, out, scale = '2', width = '1200'] = process.argv.slice(2);
const exe = process.env.CHROME || '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const browser = await chromium.launch({ executablePath: exe, args: ['--disable-gpu', '--allow-file-access-from-files'] });
const page = await browser.newPage({ deviceScaleFactor: Number(scale), viewport: { width: Number(width), height: 600 } });
const url = 'file://' + path.resolve(inp);
if (inp.endsWith('.svg')) {
  const fs = await import('node:fs');
  const svg = fs.readFileSync(inp, 'utf8').replace(/^<\?xml[^>]*>/, '');
  await page.setContent(`<html><body style="margin:8px;background:#fff">${svg}</body></html>`);
  await page.waitForLoadState('load');
} else {
  await page.goto(url, { waitUntil: 'load' });
}
await page.waitForTimeout(200);
await page.screenshot({ path: out, fullPage: true, timeout: 60000 });
await browser.close();
