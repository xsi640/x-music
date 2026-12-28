import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const designDir = path.resolve(__dirname, "..");
const repoDir = path.resolve(designDir, "..");
const outDir = path.join(repoDir, "crates", "x-music-app", "assets", "backgrounds");
const pageUrl = pathToFileURL(path.join(designDir, "index.html")).href;
const require = createRequire(import.meta.url);
const playwrightPath =
  process.env.PLAYWRIGHT_PATH ||
  "E:/software/nodejs/cache/_npx/9833c18b2d85bc59/node_modules/playwright";
const sharpPath =
  process.env.SHARP_PATH ||
  "E:/software/nodejs/cache/_npx/285d80bf9d65b814/node_modules/sharp";
const { chromium } = require(playwrightPath);
const sharp = require(sharpPath);

// Each board exports only its atmosphere layer. Editorial only keeps the paper
// and grain; its library rules are drawn dynamically to follow the app sidebar.
const themes = [
  {
    key: "aurora",
    board: "#aurora-now .board",
    keep: ".aurora-scene",
    background: "#061015",
  },
  {
    key: "neon",
    board: "#neon-playlist .board",
    keep: ".neon-bg",
    background: "#06020d",
  },
  {
    key: "vinyl",
    board: "#vinyl-library .board",
    keep: ".va-paper-noise",
    background: "#0d0a08",
  },
  {
    key: "editorial",
    board: "#editorial-create .board",
    keep: null,
    background: "#f2efe7",
  },
];

fs.mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({ channel: "chrome", headless: true });
const context = await browser.newContext({
  viewport: { width: 1440, height: 960 },
  deviceScaleFactor: 1.5,
});
const page = await context.newPage();

await page.goto(pageUrl, { waitUntil: "load" });
await page.evaluate(async () => {
  await document.fonts.ready;
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
});

for (const theme of themes) {
  await page.evaluate(({ board, keep }) => {
    const element = document.querySelector(board);
    if (!element) throw new Error(`Missing board: ${board}`);
    element.style.borderRadius = "0";
    element.style.boxShadow = "none";
    for (const child of [...element.children]) {
      if (!keep || !child.matches(keep)) {
        child.style.display = "none";
      }
    }
    element.scrollIntoView({ block: "center" });
  }, theme);

  await page.waitForTimeout(100);

  const png = await page.locator(theme.board).screenshot({ type: "png" });
  const target = path.join(outDir, `${theme.key}.webp`);
  const output = await sharp(png)
    .flatten({ background: theme.background })
    .webp({ quality: 92, effort: 6 })
    .toFile(target);
  console.log(
    `${theme.key}: ${output.width}x${output.height}, ${(output.size / 1024).toFixed(0)} KiB -> ${path.relative(repoDir, target)}`,
  );
}

await browser.close();
