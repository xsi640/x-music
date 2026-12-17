import { readFile, writeFile, mkdir } from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const fontDir = path.join(root, 'assets', 'fonts');
await mkdir(fontDir, { recursive: true });

const ua = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const html = await readFile(path.join(root, 'index.html'), 'utf8');
const glyphs = [...new Set([...html].filter(ch => ch.codePointAt(0) > 127))].join('') + 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,:;!?/+-–—()[]%·…“”‘’';

const latinFamilies = [
  ['Sora', 'Sora:wght@300..800'],
  ['Chakra Petch', 'Chakra+Petch:wght@400;500;600;700'],
  ['Share Tech Mono', 'Share+Tech+Mono'],
  ['Cormorant Garamond', 'Cormorant+Garamond:ital,wght@0,500;0,600;0,700;1,500;1,600'],
  ['Manrope', 'Manrope:wght@400..800'],
  ['Archivo', 'Archivo:wdth,wght@75..125,100..900'],
  ['Instrument Serif', 'Instrument+Serif:ital@0;1'],
];

const slug = s => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
let output = '/* Locally bundled open-source font subsets for the X-MUSIC design studies. */\n';
let count = 0;

async function saveCss(css, prefix, keep) {
  const blocks = css.match(/\/\*[\s\S]*?\*\/\s*@font-face\s*\{[^}]*\}|@font-face\s*\{[^}]*\}/g) || [];
  for (let index = 0; index < blocks.length; index++) {
    const block = blocks[index];
    if (keep && !keep(block, index)) continue;
    const url = block.match(/url\((https:[^)]+)\)/)?.[1];
    if (!url) continue;
    const file = `${prefix}-${index}.woff2`;
    const response = await fetch(url, { headers: { 'User-Agent': ua } });
    if (!response.ok) throw new Error(`Font download failed: ${response.status} ${url}`);
    await writeFile(path.join(fontDir, file), Buffer.from(await response.arrayBuffer()));
    const clean = block
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/src:\s*url\([^)]+\)\s*format\(['"]?woff2['"]?\);?/, `src: url("fonts/${file}") format("woff2");`)
      .trim();
    output += clean + '\n';
    count++;
  }
}

for (const [family, query] of latinFamilies) {
  const url = `https://fonts.googleapis.com/css2?family=${query}&display=swap`;
  const response = await fetch(url, { headers: { 'User-Agent': ua } });
  const css = await response.text();
  if (!response.ok) throw new Error(`CSS request failed for ${family}: ${css.slice(0, 120)}`);
  await saveCss(css, slug(family), block => /\/\*\s*(latin|latin-ext)\s*\*\//.test(block));
}

for (const [family, query] of [
  ['Noto Sans SC', 'Noto+Sans+SC:wght@300..800'],
  ['Noto Serif SC', 'Noto+Serif+SC:wght@500..800'],
]) {
  const url = `https://fonts.googleapis.com/css2?family=${query}&text=${encodeURIComponent(glyphs)}&display=swap`;
  const response = await fetch(url, { headers: { 'User-Agent': ua } });
  const css = await response.text();
  if (!response.ok) throw new Error(`Subset request failed for ${family}: ${css.slice(0, 120)}`);
  await saveCss(css, slug(family) + '-subset');
}

await writeFile(path.join(root, 'assets', 'fonts.css'), output, 'utf8');
console.log(`Downloaded ${count} font files -> assets/fonts.css`);
