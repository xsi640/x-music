import { createRequire } from 'module';
const require = createRequire(import.meta.url);
const { chromium } = require('E:/software/nodejs/cache/_npx/9833c18b2d85bc59/node_modules/playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const ctx = await browser.newContext({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 1, ignoreHTTPSErrors: true, locale: 'en-US', userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36' });
const page = await ctx.newPage();
const sites = [
 ['recent','https://recent.design/'],
 ['fwa','https://thefwa.com/'],
 ['lusion','https://lusion.co/'],
 ['activetheory','https://activetheory.net/'],
 ['locomotive','https://locomotive.ca/en'],
 ['studiofreight','https://studiofreight.com/'],
 ['readymag','https://readymag.com/'],
 ['linear','https://linear.app/'],
 ['endel','https://endel.io/'],
 ['teenage','https://teenage.engineering/'],
 ['spotifydesign','https://spotify.design/'],
 ['dinamo','https://dinamo.com/'],
 ['instrument','https://www.instrument.com/'],
 ['ueno','https://ueno.co/'],
];
for (const [name,url] of sites) {
  try {
    const r = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 30000 });
    await page.waitForTimeout(2500);
    const info = await page.evaluate(() => {
      const b = getComputedStyle(document.body);
      const hs = [...document.querySelectorAll('h1,h2')].slice(0,8).map(e=>e.innerText.trim().replace(/\s+/g,' ')).filter(Boolean);
      return { bg:b.backgroundColor, fg:b.color, font:b.fontFamily, headings:hs };
    });
    console.log(JSON.stringify({name,status:r?.status(),url:page.url(),title:await page.title(),...info}));
    await page.screenshot({ path: `design/research/${name}.png`, timeout: 15000 });
  } catch (e) { console.log(JSON.stringify({name,err:String(e).slice(0,160)})); }
}
await browser.close();
