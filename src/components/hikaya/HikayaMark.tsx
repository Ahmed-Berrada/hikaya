import React from "react";

// The same paths as scripts/hikaya/brand/mark.mjs, which renders the icons.
const FINGER_PATH = "M43 17A7 7 0 0 1 57 17V65A7 7 0 0 1 43 65Z";
const LIPS_PATHS = [
  "M8 60C14 51 24 47 35 48V72C24 73 14 69 8 60Z",
  "M92 60C86 51 76 47 65 48V72C76 73 86 69 92 60Z",
];

// A slow breath of the finger's opacity, off under reduced motion.
const BREATHE_CSS =
  "@keyframes psst-finger-breathe{0%,100%{opacity:1}50%{opacity:.55}}" +
  ".psst-finger-breathe{animation:psst-finger-breathe 2.4s ease-in-out infinite}" +
  "@media (prefers-reduced-motion: reduce){.psst-finger-breathe{animation:none}}";

interface HikayaMarkProps {
  /** Width and height in px. */
  size: number;
  /** Draw the Majorelle tile behind it, as on the app icon. */
  tile?: boolean;
  /** Let the finger breathe gently, as if about to whisper. */
  blink?: boolean;
  className?: string;
}

/**
 * Psst's mark: the shush, a saffron finger to closed lips. Paper lips on
 * the Majorelle tile, or the current text colour without it. Decorative;
 * the name is said next to it.
 */
const HikayaMark: React.FC<HikayaMarkProps> = ({
  size,
  tile = false,
  blink = false,
  className = "",
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 100 100"
    aria-hidden="true"
    className={`shrink-0 ${className}`}
  >
    {blink && <style>{BREATHE_CSS}</style>}
    {tile && <rect width="100" height="100" rx="22" fill="#2E44B8" />}
    <g transform={tile ? "translate(14 20.5) scale(0.72)" : "translate(0 9)"}>
      {LIPS_PATHS.map((d) => (
        <path key={d} d={d} fill={tile ? "#FFFBF1" : "currentColor"} />
      ))}
      <path
        d={FINGER_PATH}
        fill="#F5AE1F"
        className={blink ? "psst-finger-breathe" : undefined}
      />
    </g>
  </svg>
);

export default HikayaMark;
