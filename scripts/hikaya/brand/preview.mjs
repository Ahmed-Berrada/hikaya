// Renders the mark's variants side by side, to look at: node preview.mjs out.png
import { chromium } from "playwright";
import { mark, INK, SHEET, TILE, WARN_DARK, WARN_LIGHT } from "./mark.mjs";

const STATES = ["idle", "recording", "transcribing"];
const tile = (size) => [
  ...STATES.map((state) => mark({ size, background: TILE, inset: 14, state })),
  mark({ size, background: TILE, inset: 14, state: "idle", warning: true }),
];
const mono = (size, color, warn) => [
  ...STATES.map((state) => mark({ size, glyph: color, accent: color, state })),
  mark({
    size,
    glyph: color,
    accent: color,
    state: "idle",
    warning: true,
    warn,
  }),
];
const row = (bg, cells) =>
  `<div style="background:${bg};padding:12px;display:flex;gap:16px;align-items:center">${cells.join("")}</div>`;

const html = `<body style="margin:0;padding:24px;background:${SHEET};display:flex;flex-direction:column;gap:16px;width:1040px">
${row(SHEET, tile(200))}
${row(SHEET, [...tile(32), ...tile(16)])}
${row(SHEET, mono(64, INK, WARN_LIGHT))}
${row("#EEEAE1", [...mono(32, INK, WARN_LIGHT), ...mono(16, INK, WARN_LIGHT)])}
${row("#1F1F1F", [...mono(32, SHEET, WARN_DARK), ...mono(16, SHEET, WARN_DARK)])}
</body>`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1088, height: 560 } });
await page.setContent(html);
await page.screenshot({
  path: process.argv[2] ?? "preview.png",
  fullPage: true,
});
await browser.close();
