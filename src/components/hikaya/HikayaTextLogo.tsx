import React from "react";
import { APP_NAME } from "@/hikaya/brand";

interface HikayaTextLogoProps {
  width?: number;
  className?: string;
}

/**
 * The wordmark: the name in the display serif, lowercase and italic,
 * followed by the mark's saffron cursor, the text appearing as you speak.
 */
const HikayaTextLogo: React.FC<HikayaTextLogoProps> = ({
  width,
  className = "",
}) => (
  <span
    role="img"
    aria-label={APP_NAME}
    style={{ width }}
    className={`flex items-end justify-center gap-[3px] select-none ${className}`}
  >
    <span
      aria-hidden="true"
      className="font-display text-[32px] font-medium italic leading-[0.75] tracking-[-0.03em] lowercase"
    >
      {APP_NAME}
    </span>
    <span
      aria-hidden="true"
      className="mb-[1px] inline-block h-[19px] w-[8px] rounded-[2px] bg-[#f6bd4f]"
    />
  </span>
);

export default HikayaTextLogo;
