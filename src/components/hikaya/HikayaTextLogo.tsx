import React from "react";
import { APP_NAME } from "@/hikaya/brand";

interface HikayaTextLogoProps {
  /** Width of the box in px; the wordmark sits at its start. */
  width?: number;
  /** Font size in px: 30 in the sidebar, 40 in onboarding. */
  size?: number;
  className?: string;
}

const LETTERS = APP_NAME.toLowerCase().split("");

/**
 * The wordmark: the name in lowercase Fraunces italic, soft and a little
 * wonky, with the "ss" pair kerned tight like a hiss, then the saffron
 * finger raised after it. Decorative parts are hidden; the name is the label.
 */
const HikayaTextLogo: React.FC<HikayaTextLogoProps> = ({
  width,
  size = 30,
  className = "",
}) => (
  <span
    role="img"
    aria-label={APP_NAME}
    style={{ width, fontSize: size }}
    className={`flex items-baseline justify-start select-none ${className}`}
  >
    <span
      aria-hidden="true"
      style={{
        fontFamily: "var(--font-display)",
        fontStyle: "italic",
        fontWeight: 540,
        fontVariationSettings: "'SOFT' 100, 'WONK' 1, 'opsz' 72",
        letterSpacing: "-0.01em",
        lineHeight: 1,
      }}
      className="text-text"
    >
      {LETTERS.map((letter, i) => (
        <span
          key={i}
          style={
            letter === "s" && LETTERS[i + 1] === "s"
              ? { letterSpacing: "-0.045em" }
              : undefined
          }
        >
          {letter}
        </span>
      ))}
    </span>
    <span
      aria-hidden="true"
      style={{
        width: "0.12em",
        height: "0.72em",
        marginLeft: "0.09em",
        borderRadius: "0.06em",
        background: "#F5AE1F",
      }}
      className="inline-block shrink-0"
    />
  </span>
);

export default HikayaTextLogo;
