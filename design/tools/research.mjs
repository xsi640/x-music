import { createRequire } from 'module';
const require = createRequire(import.meta.url);
const { chromium } = require('E:/software/nodejs/cache/_npx/9833c18b2d85bc59/node_modules/playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const ctx = await browser.newContext({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 1, ignoreHTTPSErrors: true, locale: 'en-US', userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36' });
const page = await ctx.newPage();
const targets = [
 ['godly','https://godly.website/'],
 ['awwwards','https://www.awwwards.com/websites/'],
 ['siteinspire','https://www.siteinspire.com/'],
];
for (const [name,url] of targets) {
  try {
    const r = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 45000 });
    await page.waitForTimeout(3500);
    console.log(name, r?.status(), await page.title(), page.url());
    await page.screenshot({ path: `design/research/${name}.png` });
    const txt = await page.locator('body').innerText().catch(()=> '');
    console.log(txt.slice(0,500).replace(/\n+/g,' | '));
  } catch (e) { console.log(name, 'ERR', String(e).slice(0,300)); }
}
await browser.close();
