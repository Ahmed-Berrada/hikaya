import React from "react";
import { APP_NAME } from "@/hikaya/brand";

interface HikayaTextLogoProps {
  width?: number;
  className?: string;
}

/**
 * The wordmark: the name in the display face, lowercase, followed by the
 * safety-yellow block cursor of the mark, the text appearing as you speak.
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
      className="font-display text-[28px] font-semibold leading-[0.8] tracking-[-0.035em] lowercase"
    >
      {APP_NAME}
    </span>
    <span
      aria-hidden="true"
      className="mb-[1px] inline-block h-[20px] w-[8px] rounded-[1px] bg-[#ffc400]"
    />
  </span>
);

export default HikayaTextLogo;
