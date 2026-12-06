// Hikaya's mark: a lowercase h and a block cursor, the text appearing as you
// speak. Paper h on a Majorelle blue tile, saffron cursor. One 100×100 grid
// for every size.

export const INK = "#1c1a17";
export const SHEET = "#fffcf2";
export const YELLOW = "#f6bd4f";
export const TILE = "#2e44b8";

// The h: a stem and an arch, drawn, so no font is needed to render it.
export const H_PATH =
  "M20 16 H34 V41 C38.5 35 44.5 32 51 32 C60 32 65 37.5 65 47.5 V80 H51 V51 " +
  "C51 46 48.6 44 44.6 44 C39.2 44 34 48 34 54 V80 H20 Z";

/** The cursor beside the h, in one of the tray states. */
export function cursor(state, color) {
  switch (state) {
    case "recording": // filled: words are coming in
      return `<rect x="71" y="32" width="12" height="48" rx="1.5" fill="${color}"/>`;
    case "transcribing": // an ellipsis: writing it down
      return [72, 81, 90]
        .map((x) => `<circle cx="${x}" cy="75.5" r="4.2" fill="${color}"/>`)
        .join("");
    default: // idle: an empty block, ready
      return `<rect x="73" y="34" width="9" height="44" rx="1" fill="none" stroke="${color}" stroke-width="4"/>`;
  }
}

/** A warning badge in the top corner, cut out of what is under it. */
export function badge(color, cut) {
  return (
    `<circle cx="86" cy="15" r="14" fill="${cut}"/>` +
    `<circle cx="86" cy="15" r="11" fill="${color}"/>` +
    `<rect x="84.2" y="8" width="3.6" height="9" rx="1" fill="${cut}"/>` +
    `<circle cx="86" cy="21" r="2.1" fill="${cut}"/>`
  );
}

/** The whole mark as an SVG string. */
export function mark({
  size = 100,
  background = null,
  radius = 22,
  glyph = SHEET,
  accent = YELLOW,
  state = "recording",
  warning = false,
  inset = 0,
}) {
  const scale = (100 - 2 * inset) / 100;
  const body =
    `<g transform="translate(${inset} ${inset}) scale(${scale})">` +
    `<path d="${H_PATH}" fill="${glyph}"/>${cursor(state, accent)}` +
    (warning ? badge(accent, background ?? "transparent") : "") +
    `</g>`;
  const bg = background
    ? `<rect width="100" height="100" rx="${radius}" fill="${background}"/>`
    : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 100 100">${bg}${body}</svg>`;
}
