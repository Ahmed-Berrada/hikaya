// Psst's mark: the shush, a finger to closed lips. The finger is the heir of
// Hikaya's saffron cursor; the lips change with the state. Paper lips and a
// saffron finger on the Majorelle tile. One 100×100 grid for every size, all
// filled paths, no strokes.

export const INK = "#1D1915";
export const SHEET = "#FFFBF1"; // paper
export const YELLOW = "#F5AE1F"; // saffron
export const TILE = "#2E44B8"; // Majorelle
/** The warning badge on light surfaces, and on dark ones or the tile. */
export const WARN_LIGHT = "#9A520A";
export const WARN_DARK = "#FF9566";

// The finger: a capsule x 43–57, y 10–72. It ends at the bottom of the lips,
// so nothing hangs below them and it never reads as a plus or a dagger.
export const FINGER_PATH = "M43 17A7 7 0 0 1 57 17V65A7 7 0 0 1 43 65Z";

// Idle: closed lips, two solid halves 24 units tall.
const LIPS_CLOSED = [
  "M8 60C14 51 24 47 35 48V72C24 73 14 69 8 60Z",
  "M92 60C86 51 76 47 65 48V72C76 73 86 69 92 60Z",
];
// Recording: the mouth opens. Each half is 36 tall with an even-odd hole 14
// tall on its inner edge, a C open toward the finger.
const LIPS_OPEN = [
  "M6 60C12 47 23 41 35 42V78C23 79 12 73 6 60ZM18 60C22 55 28 53 35 53V67C28 67 22 65 18 60Z",
  "M94 60C88 47 77 41 65 42V78C77 79 88 73 94 60ZM82 60C78 55 72 53 65 53V67C72 67 78 65 82 60Z",
];
// Transcribing: the lips become four dots around the finger.
const DOTS_X = [11, 29, 71, 89];

/** The lips beside the finger, in one of the tray states. */
export function lips(state, color) {
  switch (state) {
    case "recording":
      return LIPS_OPEN.map(
        (d) => `<path fill="${color}" fill-rule="evenodd" d="${d}"/>`,
      ).join("");
    case "transcribing":
      return DOTS_X.map(
        (x) => `<circle cx="${x}" cy="60" r="5" fill="${color}"/>`,
      ).join("");
    default: // idle
      return LIPS_CLOSED.map((d) => `<path fill="${color}" d="${d}"/>`).join(
        "",
      );
  }
}

/** The badge's cut: a mask that hides the glyph under a circle in the corner. */
export function badgeMask(id) {
  return (
    `<mask id="${id}" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100">` +
    `<rect width="100" height="100" fill="#fff"/>` +
    `<circle cx="84" cy="18" r="14" fill="#000"/></mask>`
  );
}

/** A warning badge in the top corner: a disc with a cut-out "!". */
export function badge(color) {
  return `<path fill="${color}" fill-rule="evenodd" d="M84 7A11 11 0 1 0 84 29A11 11 0 1 0 84 7ZM82.2 11H85.8V20H82.2ZM84 22A2.1 2.1 0 1 0 84 26.2A2.1 2.1 0 1 0 84 22Z"/>`;
}

let maskCount = 0;

/**
 * The whole mark as an SVG string.
 * - glyph: the lips' colour; accent: the finger's colour.
 * - warn: the badge's colour, when warning is set (defaults by background).
 * - inset: the margin inside a tile, in grid units. The glyph (y 10–72) is
 *   centred vertically, as on the app icon (inset 14 → translate(14 20.5)).
 */
export function mark({
  size = 100,
  background = null,
  radius = 22,
  glyph = SHEET,
  accent = YELLOW,
  state = "idle",
  warning = false,
  warn = null,
  inset = 0,
}) {
  const scale = (100 - 2 * inset) / 100;
  const dy = 50 - 41 * scale; // 41: the vertical centre of finger and lips
  const id = `psst-cut-${++maskCount}`;
  const glyphParts =
    `<path fill="${accent}" d="${FINGER_PATH}"/>` + lips(state, glyph);
  const badgeColor = warn ?? (background ? WARN_DARK : glyph);
  const inner = warning
    ? `${badgeMask(id)}<g mask="url(#${id})">${glyphParts}</g>${badge(badgeColor)}`
    : glyphParts;
  const body = `<g transform="translate(${inset} ${+dy.toFixed(2)}) scale(${scale})">${inner}</g>`;
  const bg = background
    ? `<rect width="100" height="100" rx="${radius}" fill="${background}"/>`
    : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 100 100">${bg}${body}</svg>`;
}
