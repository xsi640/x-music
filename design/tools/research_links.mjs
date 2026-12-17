import { createRequire } from 'module';
const require = createRequire(import.meta.url);
const { chromium } = require('E:/software/nodejs/cache/_npx/9833c18b2d85bc59/node_modules/playwright');
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const ctx = await browser.newContext({ viewport: { width: 1440, height: 1000 }, ignoreHTTPSErrors: true, locale: 'en-US', userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36' });
const page = await ctx.newPage();
for (const [name,url] of [['recent','https://recent.design/'],['siteinspire','https://www.siteinspire.com/'],['fwa','https://thefwa.com/']]) {
  await page.goto(url,{waitUntil:'domcontentloaded',timeout:40000}); await page.waitForTimeout(2500);
  const links = await page.evaluate(()=>[...document.querySelectorAll('a')].map(a=>({t:a.innerText.trim().replace(/\s+/g,' ').slice(0,100),h:a.href})).filter(x=>x.t && x.h).slice(-70));
  console.log('\n### '+name); console.log(links.map(x=>x.t+' :: '+x.h).join('\n'));
}
await page.goto('https://www.siteinspire.com/',{waitUntil:'domcontentloaded',timeout:40000});
const cats = await page.evaluate(()=>[...document.querySelectorAll('a')].filter(a=>/music|sound|audio|record|radio|album/i.test(a.innerText+a.href)).map(a=>({t:a.innerText.trim().replace(/\s+/g,' '),h:a.href})).slice(0,30));
console.log('\n### music categories'); console.log(cats);
await browser.close();
