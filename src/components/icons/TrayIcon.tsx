/** The tray icon, as in scripts/hikaya/brand/mark.mjs: Psst's shush, a
 * finger to the lips, where the lips change with the state (closed when idle,
 * an open mouth when recording, four dots when transcribing). Uses
 * currentColor, like a macOS template image. */
type TrayIconState = "idle" | "recording" | "transcribing";

const FINGER_PATH = "M43 17A7 7 0 0 1 57 17V65A7 7 0 0 1 43 65Z";

const LIPS_CLOSED = [
  "M8 60C14 51 24 47 35 48V72C24 73 14 69 8 60Z",
  "M92 60C86 51 76 47 65 48V72C76 73 86 69 92 60Z",
];
// Each half has an even-odd hole on its inner edge: a C open toward the finger.
const LIPS_OPEN = [
  "M6 60C12 47 23 41 35 42V78C23 79 12 73 6 60ZM18 60C22 55 28 53 35 53V67C28 67 22 65 18 60Z",
  "M94 60C88 47 77 41 65 42V78C77 79 88 73 94 60ZM82 60C78 55 72 53 65 53V67C72 67 78 65 82 60Z",
];
const DOTS_X = [11, 29, 71, 89];

const Lips = ({ state }: { state: TrayIconState }) => {
  if (state === "recording") {
    return (
      <>
        {LIPS_OPEN.map((d) => (
          <path key={d} d={d} fillRule="evenodd" />
        ))}
      </>
    );
  }
  if (state === "transcribing") {
    return (
      <>
        {DOTS_X.map((x) => (
          <circle key={x} cx={x} cy="60" r="5" />
        ))}
      </>
    );
  }
  return (
    <>
      {LIPS_CLOSED.map((d) => (
        <path key={d} d={d} />
      ))}
    </>
  );
};

const TrayIcon = ({
  state,
  size,
}: {
  state: TrayIconState;
  size: number | string;
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 100 100"
    className="fill-current"
    xmlns="http://www.w3.org/2000/svg"
  >
    {/* Centred vertically, as mark.mjs does: the glyph's middle is y 41. */}
    <g transform="translate(0 9)">
      <path d={FINGER_PATH} />
      <Lips state={state} />
    </g>
  </svg>
);

export default TrayIcon;
