// Opens contact-sheet/index.html in headless Chromium, waits for the in-page coarse check and saves
// it as JSON; optionally screenshots row ranges for a quick look.
// Usage: node measure_sheet.mjs <sp-pdf dir> <out.json> [shots-dir rows-per-shot]
import { chromium } from 'playwright-core';
import fs from 'node:fs';
import path from 'node:path';
const [root, outJson, shots, per = '25'] = process.argv.slice(2);
const exe = process.env.CHROME || '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const browser = await chromium.launch({ executablePath: exe, args: ['--disable-gpu', '--allow-file-access-from-files'] });
const page = await browser.newPage({ viewport: { width: 1900, height: 900 }, deviceScaleFactor: 1 });
await page.goto('file://' + path.resolve(root, 'contact-sheet/index.html'), { waitUntil: 'load' });
await page.waitForFunction(() => Array.isArray(window.__coarse), null, { timeout: 60000 });
const coarse = await page.evaluate(() => window.__coarse);
fs.writeFileSync(outJson, JSON.stringify(coarse, null, 1));
const lv = coarse.reduce((a, r) => { a[r.level] = (a[r.level] || 0) + 1; return a; }, {});
console.log('rows', coarse.length, 'levels {0 ok, 1 aspect warning, 2 missing/empty}:', lv);
if (shots) {
  fs.mkdirSync(shots, { recursive: true });
  const rows = await page.$$('tbody tr');
  const n = Number(per);
  for (let i = 0; i < rows.length; i += n) {
    const first = await rows[i].boundingBox();
    const last = await rows[Math.min(i + n, rows.length) - 1].boundingBox();
    await page.screenshot({ path: path.join(shots, `rows-${String(i + 1).padStart(3, '0')}.png`), clip: { x: 0, y: first.y, width: 1900, height: last.y + last.height - first.y }, fullPage: true });
  }
}
await browser.close();
