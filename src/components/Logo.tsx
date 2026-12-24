import { useId } from "react";

interface LogoProps {
  size?: number;
  className?: string;
}

/**
 * OpenFing brand mark: an open radar/fingerprint loop around a discovered
 * device node. The concentric broken rings combine network scanning with
 * device fingerprinting; the dark squircle keeps it legible on any surface.
 */
export default function Logo({ size = 28, className }: LogoProps) {
  const raw = useId().replace(/[^a-zA-Z0-9]/g, "");
  const bg = `of-bg-${raw}`;
  const glow = `of-glow-${raw}`;
  const mark = `of-mark-${raw}`;
  const edge = `of-edge-${raw}`;
  const dot = `of-dot-${raw}`;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 512 512"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={bg} x1="0" y1="0" x2="512" y2="512" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#0B1024" />
          <stop offset="0.55" stopColor="#111B4B" />
          <stop offset="1" stopColor="#1B2C8F" />
        </linearGradient>
        <radialGradient id={glow} cx="512" cy="0" r="1" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#38BDF8" stopOpacity="0.38" />
          <stop offset="0.55" stopColor="#6366F1" stopOpacity="0.08" />
          <stop offset="1" stopColor="#6366F1" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={mark} x1="110" y1="110" x2="410" y2="430" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#67E8F9" />
          <stop offset="0.5" stopColor="#38BDF8" />
          <stop offset="1" stopColor="#818CF8" />
        </linearGradient>
        <linearGradient id={edge} x1="0" y1="0" x2="512" y2="512" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#FFFFFF" stopOpacity="0.26" />
          <stop offset="0.5" stopColor="#FFFFFF" stopOpacity="0.04" />
          <stop offset="1" stopColor="#FFFFFF" stopOpacity="0.12" />
        </linearGradient>
        <radialGradient id={dot} cx="0.35" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#FFFFFF" />
          <stop offset="1" stopColor="#BAE6FD" />
        </radialGradient>
      </defs>

      <rect width="512" height="512" rx="116" fill={`url(#${bg})`} />
      <rect width="512" height="512" rx="116" fill={`url(#${glow})`} />
      <rect x="3" y="3" width="506" height="506" rx="113" stroke={`url(#${edge})`} strokeWidth="6" />

      <g fill="none" stroke={`url(#${mark})`} strokeWidth="28" strokeLinecap="round">
        <path d="M 423.3 316.9 A 178 178 0 1 1 345.0 101.8" />
        <path d="M 210.9 132.0 A 132 132 0 1 1 154.9 340.8" />
        <path d="M 227.3 334.9 A 84 84 0 1 1 320.3 310.0" />
      </g>
      <circle cx="256" cy="256" r="63" stroke="#FFFFFF" strokeOpacity="0.14" strokeWidth="4" />
      <circle cx="256" cy="256" r="38" fill={`url(#${dot})`} />
    </svg>
  );
}
