// Renders Psst's icons from mark.mjs. From the repository root:
//   node scripts/hikaya/brand/render.mjs
//   bun run tauri icon src-tauri/icons/hikaya-1024.png
// The tray icons keep Handy's file names, so tray.rs needs no change.
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { mark, INK, SHEET, TILE, WARN_DARK, WARN_LIGHT } from "./mark.mjs";

const out = (name) =>
  fileURLToPath(new URL(`../../../src-tauri/${name}`, import.meta.url));

const tray = {
  // Dark menu bars: the mono shush in paper; the badge in apricot.
  "resources/tray_idle.png": { glyph: SHEET, accent: SHEET, state: "idle" },
  "resources/tray_recording.png": {
    glyph: SHEET,
    accent: SHEET,
    state: "recording",
  },
  "resources/tray_transcribing.png": {
    glyph: SHEET,
    accent: SHEET,
    state: "transcribing",
  },
  "resources/tray_idle_warning.png": {
    glyph: SHEET,
    accent: SHEET,
    state: "idle",
    warning: true,
    warn: WARN_DARK,
  },
  // Light menu bars: the same shapes in ink; the badge in dark amber.
  "resources/tray_idle_dark.png": { glyph: INK, accent: INK, state: "idle" },
  "resources/tray_recording_dark.png": {
    glyph: INK,
    accent: INK,
    state: "recording",
  },
  "resources/tray_transcribing_dark.png": {
    glyph: INK,
    accent: INK,
    state: "transcribing",
  },
  "resources/tray_idle_warning_dark.png": {
    glyph: INK,
    accent: INK,
    state: "idle",
    warning: true,
    warn: WARN_LIGHT,
  },
  // Colored (Linux): the app icon's Majorelle tile, paper lips, saffron finger.
  "resources/handy.png": { background: TILE, inset: 10, state: "idle" },
  "resources/recording.png": {
    background: TILE,
    inset: 10,
    state: "recording",
  },
  "resources/transcribing.png": {
    background: TILE,
    inset: 10,
    state: "transcribing",
  },
  "resources/handy_warning.png": {
    background: TILE,
    inset: 10,
    state: "idle",
    warning: true,
  },
};

const browser = await chromium.launch();
const page = await browser.newPage();
async function render(svg, size, path) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(
    `<body style="margin:0;background:transparent">${svg}</body>`,
  );
  await page.locator("svg").screenshot({ path, omitBackground: true });
}
for (const [name, options] of Object.entries(tray)) {
  await render(mark({ size: 64, ...options }), 64, out(name));
}
// The app icon's master, for `tauri icon`: the idle shush on the tile.
await render(
  mark({ size: 1024, background: TILE, inset: 14, state: "idle" }),
  1024,
  out("icons/hikaya-1024.png"),
);
await browser.close();
console.log(
  `rendered ${Object.keys(tray).length} tray icons and icons/hikaya-1024.png`,
);
