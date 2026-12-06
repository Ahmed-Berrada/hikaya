import React from "react";

/** Drawn h; the same path as scripts/hikaya/brand/mark.mjs, which renders the icons. */
const H_PATH =
  "M20 16 H34 V41 C38.5 35 44.5 32 51 32 C60 32 65 37.5 65 47.5 V80 H51 V51 " +
  "C51 46 48.6 44 44.6 44 C39.2 44 34 48 34 54 V80 H20 Z";

interface HikayaMarkProps {
  /** Width and height in px. */
  size: number;
  /** Draw the ink tile behind it, as on the app icon. */
  tile?: boolean;
  /** Blink the cursor, as text waiting to be typed. */
  blink?: boolean;
  className?: string;
}

/**
 * Hikaya's mark: a lowercase h and a safety-yellow block cursor, the text
 * appearing as you speak. Decorative; the name is said next to it.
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
    {tile && <rect width="100" height="100" rx="22" fill="#121417" />}
    <g transform={tile ? "translate(14 14) scale(0.72)" : undefined}>
      <path d={H_PATH} fill={tile ? "#f7f8f9" : "currentColor"} />
      <rect
        x="71"
        y="32"
        width="12"
        height="48"
        rx="1.5"
        fill="#ffc400"
        className={blink ? "hikaya-cursor-blink" : undefined}
      />
    </g>
  </svg>
);

export default HikayaMark;
