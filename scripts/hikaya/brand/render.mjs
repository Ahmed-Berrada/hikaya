// Renders Hikaya's icons from mark.mjs. From the repository root:
//   node scripts/hikaya/brand/render.mjs
//   bun run tauri icon src-tauri/icons/hikaya-1024.png
// The tray icons keep Handy's file names, so tray.rs needs no change.
import { chromium } from "playwright";
import { mark, INK, SHEET, YELLOW, TILE } from "./mark.mjs";

const out = (name) =>
  new URL(`../../../src-tauri/${name}`, import.meta.url).pathname;

const tray = {
  // Dark menu bars: a light glyph; recording lights the cursor yellow.
  "resources/tray_idle.png": { glyph: SHEET, accent: SHEET, state: "idle" },
  "resources/tray_recording.png": {
    glyph: SHEET,
    accent: YELLOW,
    state: "recording",
  },
  "resources/tray_transcribing.png": {
    glyph: SHEET,
    accent: SHEET,
    state: "transcribing",
  },
  "resources/tray_idle_warning.png": {
    glyph: SHEET,
    accent: YELLOW,
    state: "idle",
    warning: true,
  },
  // Light menu bars: ink; yellow would not show on them.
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
  },
  // Colored (Linux): the app icon's Majorelle tile.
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
// The app icon's master, for `tauri icon`.
await render(
  mark({ size: 1024, background: TILE, inset: 14, state: "recording" }),
  1024,
  out("icons/hikaya-1024.png"),
);
await browser.close();
console.log(
  `rendered ${Object.keys(tray).length} tray icons and icons/hikaya-1024.png`,
);
