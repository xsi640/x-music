import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const designDir = path.resolve(__dirname, "..");
const previewDir = path.join(designDir, "previews");
const pageUrl = pathToFileURL(path.join(designDir, "index.html")).href;
const require = createRequire(import.meta.url);
const playwrightPath = process.env.PLAYWRIGHT_PATH || "E:/software/nodejs/cache/_npx/9833c18b2d85bc59/node_modules/playwright";
const { chromium } = require(playwrightPath);

const boards = [
  ["aurora-now", "01-aurora-now.png"],
  ["aurora-search", "02-aurora-search.png"],
  ["neon-playlist", "03-neon-playlist.png"],
  ["vinyl-library", "04-vinyl-library.png"],
  ["editorial-create", "05-editorial-create.png"],
];

const keySelectors = {
  "aurora-now": [".winbar", ".an-side", ".an-main", ".an-hero", ".an-lyrics", ".glass-player"],
  "aurora-search": [".winbar", ".as-side", ".as-content", ".as-playlists", ".as-songs", ".glass-player"],
  "neon-playlist": [".neon-bar", ".neon-rail", ".neon-main", ".neon-workspace", ".np-workspace", ".np-tracks", ".np-lyric-panel", ".neon-transport"],
  "vinyl-library": [".va-top", ".va-layout", ".va-side", ".va-main", ".va-lyrics", ".va-bottom"],
  "editorial-create": [".ed-top", ".ed-rail", ".ed-base", ".ed-modal", ".ed-modal-head", ".ed-modal-body", ".ed-left", ".ed-right", ".ed-modal-foot", ".ed-cover-builder", ".ed-selected-list"],
};

fs.mkdirSync(previewDir, { recursive: true });

const browser = await chromium.launch({ channel: "chrome", headless: true });
const context = await browser.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: 1 });
const page = await context.newPage();
const consoleErrors = [];
const pageErrors = [];
page.on("console", (message) => {
  if (message.type() === "error") consoleErrors.push(message.text());
});
page.on("pageerror", (error) => pageErrors.push(error.message));

await page.goto(pageUrl, { waitUntil: "load" });
await page.evaluate(async () => {
  await document.fonts.ready;
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
});
await page.waitForTimeout(350);

const report = await page.evaluate(({ boardIds, keySelectors }) => {
  const round = (value) => Math.round(value * 10) / 10;
  const rectOf = (element) => {
    const rect = element.getBoundingClientRect();
    return {
      x: round(rect.x),
      y: round(rect.y),
      w: round(rect.width),
      h: round(rect.height),
      right: round(rect.right),
      bottom: round(rect.bottom),
    };
  };
  const describeElement = (element) => {
    const classes = typeof element.className === "string" ? element.className.trim().split(/\s+/).filter(Boolean) : [];
    return `${element.tagName.toLowerCase()}${element.id ? `#${element.id}` : ""}${classes.length ? `.${classes.join(".")}` : ""}`;
  };
  const isVisible = (element) => {
    if (!(element instanceof Element)) return false;
    const style = getComputedStyle(element);
    if (style.display === "none" || style.visibility === "hidden" || Number(style.opacity) === 0) return false;
    const rect = element.getBoundingClientRect();
    return rect.width >= 1 && rect.height >= 1;
  };
  const isDecoration = (element) => {
    const classes = typeof element.className === "string" ? element.className.split(/\s+/) : [];
    return classes.some((name) => /^(au-blob|au-ribbon|grain|neon-grid|neon-sun|neon-scan|neon-noise|vinyl-noise|vinyl-grain|va-paper-noise|noise|glow|halo|cover-halo|cover-glass|va-deck-shadow|va-grooves|va-sheen|va-wear|ed-dim)$/.test(name));
  };
  const dedup = (items, limit = 30) => {
    const seen = new Set();
    return items.filter((item) => {
      const key = `${item.element}|${item.text || ""}|${item.fontSize || ""}`;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    }).slice(0, limit);
  };
  const loadedFonts = [...document.fonts].filter((face) => face.status === "loaded").map((face) => `${face.family.replace(/["']/g, "")}:${face.weight}:${face.style}`);

  return {
    title: document.title,
    viewport: { w: innerWidth, h: innerHeight },
    fonts: {
      status: document.fonts.status,
      loadedCount: loadedFonts.length,
      families: [...new Set(loadedFonts.map((item) => item.split(":")[0]))].sort(),
      checks: Object.fromEntries(
        ["Sora", "Manrope", "Archivo", "Instrument Serif", "Noto Sans SC", "Noto Serif SC", "Chakra Petch", "Cormorant Garamond", "Share Tech Mono"].map((family) => [family, document.fonts.check(`16px "${family}"`)]),
      ),
    },
    boards: boardIds.map((id) => {
      const host = document.getElementById(id);
      const board = host?.querySelector(".board");
      if (!host || !board) return { id, missing: true };
      const base = board.getBoundingClientRect();
      const boardStyle = getComputedStyle(board);
      const all = [...board.querySelectorAll("*")];
      const outOfBounds = [];
      const clippedText = [];
      const smallText = [];
      const textBoxes = [];
      const seenSmall = new Set();

      for (const element of all) {
        if (!(element instanceof HTMLElement) && !(element instanceof SVGElement)) continue;
        if (isDecoration(element)) continue;
        if (!isVisible(element)) continue;
        const style = getComputedStyle(element);
        const rect = element.getBoundingClientRect();
        if (element instanceof SVGElement) continue;

        const over = Math.max(base.left - rect.left, base.top - rect.top, rect.right - base.right, rect.bottom - base.bottom);
        if (over > 2) {
          outOfBounds.push({ element: describeElement(element), over: round(over), rect: rectOf(element), text: (element.textContent || "").trim().replace(/\s+/g, " ").slice(0, 54) });
        }

        const directText = [...element.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE).map((node) => node.textContent.trim()).filter(Boolean).join(" ");
        if (directText && element.children.length <= 3) {
          const horizontalClip = element.scrollWidth > element.clientWidth + 2 && style.overflowX !== "visible";
          const verticalClip = element.scrollHeight > element.clientHeight + 2 && style.overflowY !== "visible";
          if (horizontalClip || verticalClip) {
            clippedText.push({ element: describeElement(element), clipX: element.scrollWidth - element.clientWidth, clipY: element.scrollHeight - element.clientHeight, overflow: `${style.overflowX}/${style.overflowY}`, text: directText.replace(/\s+/g, " ").slice(0, 64) });
          }
        }

        if (directText) {
          const fontSize = parseFloat(style.fontSize);
          const key = `${describeElement(element)}|${directText}|${fontSize}`;
          if (fontSize < 11.5 && !seenSmall.has(key) && element.children.length <= 2) {
            seenSmall.add(key);
            smallText.push({ element: describeElement(element), px: round(fontSize), text: directText.replace(/\s+/g, " ").slice(0, 54) });
          }
        }
      }

      const walker = document.createTreeWalker(board, NodeFilter.SHOW_TEXT, {
        acceptNode(node) {
          if (!node.textContent.trim()) return NodeFilter.FILTER_REJECT;
          const parent = node.parentElement;
          if (!parent || isDecoration(parent) || !isVisible(parent)) return NodeFilter.FILTER_REJECT;
          if (["SCRIPT", "STYLE"].includes(parent.tagName)) return NodeFilter.FILTER_REJECT;
          return NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        const node = walker.currentNode;
        const parent = node.parentElement;
        const style = getComputedStyle(parent);
        const range = document.createRange();
        range.selectNodeContents(node);
        const rects = [...range.getClientRects()].filter((rect) => rect.width > 1 && rect.height > 1);
        for (const rect of rects) {
          textBoxes.push({
            element: describeElement(parent),
            text: node.textContent.trim().replace(/\s+/g, " ").slice(0, 44),
            x: rect.left,
            y: rect.top,
            w: rect.width,
            h: rect.height,
            px: round(parseFloat(style.fontSize)),
          });
        }
      }
      const overlaps = [];
      for (let i = 0; i < textBoxes.length; i += 1) {
        for (let j = i + 1; j < textBoxes.length; j += 1) {
          const a = textBoxes[i];
          const b = textBoxes[j];
          if (a.element === b.element && a.text === b.text) continue;
          const x = Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x));
          const y = Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
          const area = x * y;
          if (area > 12 && area > Math.min(a.w * a.h, b.w * b.h) * 0.16) {
            overlaps.push({ a: `${a.element} “${a.text}”`, b: `${b.element} “${b.text}”`, overlap: { w: round(x), h: round(y) } });
          }
        }
      }

      const targets = all.filter((element) => element.matches?.("button, a, input, textarea, select, [role='button']") && isVisible(element) && !isDecoration(element));
      const undersizedTargets = [];
      for (const element of targets) {
        const rect = element.getBoundingClientRect();
        if (rect.width < 32 || rect.height < 32) {
          undersizedTargets.push({ element: describeElement(element), w: round(rect.width), h: round(rect.height), text: (element.textContent || element.getAttribute("aria-label") || "").trim().replace(/\s+/g, " ").slice(0, 42) });
        }
      }

      const baseRect = (element) => {
        const rect = element.getBoundingClientRect();
        return {
          x: round(rect.x - base.x),
          y: round(rect.y - base.y),
          w: round(rect.width),
          h: round(rect.height),
          right: round(rect.right - base.x),
          bottom: round(rect.bottom - base.y),
        };
      };
      const keys = {};
      for (const selector of keySelectors[id] || []) {
        const element = board.querySelector(selector);
        if (element) keys[selector] = baseRect(element);
      }

      return {
        id,
        rect: { w: round(base.width), h: round(base.height) },
        offset: { w: board.offsetWidth, h: board.offsetHeight },
        zoom: boardStyle.zoom || "1",
        transform: boardStyle.transform,
        scroll: { w: board.scrollWidth, h: board.scrollHeight },
        outOfBounds: dedup(outOfBounds, 28),
        clippedText: dedup(clippedText, 24),
        smallText: dedup(smallText, 44),
        undersizedTargets: dedup(undersizedTargets, 44),
        overlaps: dedup(overlaps, 28),
        keys,
      };
    }),
  };
}, { boardIds: boards.map(([id]) => id), keySelectors });

for (const [id, filename] of boards) {
  const board = page.locator(`#${id} .board`);
  await board.scrollIntoViewIfNeeded();
  await page.waitForTimeout(80);
  await board.screenshot({ path: path.join(previewDir, filename), type: "png" });
  console.log(`captured ${filename}`);
}

const failures = [];
for (const board of report.boards) {
  if (board.missing) failures.push(`${board.id}: missing board`);
  if (board.rect?.w !== 1280 || board.rect?.h !== 800) failures.push(`${board.id}: board rect is ${board.rect?.w}x${board.rect?.h}, expected 1280x800`);
  if (board.zoom !== "1") failures.push(`${board.id}: zoom is ${board.zoom}`);
  if (board.transform && board.transform !== "none") failures.push(`${board.id}: transform is ${board.transform}`);
  if (board.scroll?.w > 1280 || board.scroll?.h > 800) failures.push(`${board.id}: scroll overflow ${board.scroll?.w}x${board.scroll?.h}`);
  if (board.outOfBounds?.length) failures.push(`${board.id}: ${board.outOfBounds.length} out-of-bounds elements`);
  if (board.clippedText?.length) failures.push(`${board.id}: ${board.clippedText.length} clipped text elements`);
  if (board.overlaps?.length) failures.push(`${board.id}: ${board.overlaps.length} text overlaps`);
  const criticalSmall = (board.smallText || []).filter((item) => item.px < 10);
  if (criticalSmall.length) failures.push(`${board.id}: ${criticalSmall.length} text elements below 10px`);
}

const result = { pageUrl, consoleErrors, pageErrors, failures, ...report };
fs.writeFileSync(path.join(__dirname, "qa-report.json"), JSON.stringify(result, null, 2), "utf8");
console.log(JSON.stringify({ failures, boards: report.boards.map((board) => ({
  id: board.id,
  rect: board.rect,
  offset: board.offset,
  zoom: board.zoom,
  scroll: board.scroll,
  outOfBounds: board.outOfBounds?.length,
  clippedText: board.clippedText?.length,
  smallText: board.smallText?.length,
  criticalSmall: board.smallText?.filter((item) => item.px < 10).length,
  undersizedTargets: board.undersizedTargets?.length,
  overlaps: board.overlaps?.length,
})) }, null, 2));

await browser.close();
