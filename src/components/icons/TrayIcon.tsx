/** The tray icon, as in scripts/hikaya/brand/mark.mjs: Hikaya's h and its
 * cursor, which changes with the state. Uses currentColor, like a macOS
 * template image. */
type TrayIconState = "idle" | "recording" | "transcribing";

const H_PATH =
  "M20 16 H34 V41 C38.5 35 44.5 32 51 32 C60 32 65 37.5 65 47.5 V80 H51 V51 " +
  "C51 46 48.6 44 44.6 44 C39.2 44 34 48 34 54 V80 H20 Z";

const Cursor = ({ state }: { state: TrayIconState }) => {
  if (state === "recording") {
    return <rect x="71" y="32" width="12" height="48" rx="1.5" />;
  }
  if (state === "transcribing") {
    return (
      <>
        {[72, 81, 90].map((x) => (
          <circle key={x} cx={x} cy="75.5" r="4.2" />
        ))}
      </>
    );
  }
  return (
    <rect
      x="73"
      y="34"
      width="9"
      height="44"
      rx="1"
      fill="none"
      stroke="currentColor"
      strokeWidth="4"
    />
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
    <path d={H_PATH} />
    <Cursor state={state} />
  </svg>
);

export default TrayIcon;
