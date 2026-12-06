// Renders the mark's variants side by side, to look at: node preview.mjs out.png
import { chromium } from "playwright";
import { mark, INK, SHEET, YELLOW } from "./mark.mjs";

const cells = [
  mark({ size: 220, background: INK, inset: 14 }),
  mark({ size: 220, background: INK, inset: 14, state: "idle" }),
  mark({ size: 220, background: INK, inset: 14, state: "transcribing" }),
  mark({ size: 220, background: INK, inset: 14, state: "idle", warning: true }),
  mark({ size: 64, glyph: INK, accent: INK, state: "idle" }),
  mark({ size: 64, glyph: INK, accent: INK, state: "recording" }),
  mark({ size: 64, glyph: INK, accent: INK, state: "transcribing" }),
  mark({ size: 64, glyph: INK, accent: INK, state: "idle", warning: true }),
];
const html = `<body style="margin:0;padding:24px;background:#eceef0;display:flex;gap:24px;align-items:center;flex-wrap:wrap;width:1040px">${cells.join("")}<div style="background:#121417;padding:8px;display:flex;gap:12px">${[
  mark({ size: 32, glyph: SHEET, accent: SHEET, state: "idle" }),
  mark({ size: 32, glyph: SHEET, accent: YELLOW, state: "recording" }),
  mark({ size: 32, glyph: SHEET, accent: SHEET, state: "transcribing" }),
].join("")}</div></body>`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1088, height: 560 } });
await page.setContent(html);
await page.screenshot({
  path: process.argv[2] ?? "preview.png",
  fullPage: true,
});
await browser.close();
