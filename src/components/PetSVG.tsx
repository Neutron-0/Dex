import { useEffect, useState } from "react";

interface PetSVGProps {
  color?: string;
  mood?: "idle" | "happy" | "thinking" | "sleepy";
  size?: number;
  onClick?: () => void;
  onContextMenu?: (e: React.MouseEvent) => void;
}

/**
 * Hand-drawn cloud-ball pet with CSS animations.
 * State machine: idle → breathe, blink (random), bob (mouse near).
 * Pure SVG, no raster images.
 */
export default function PetSVG({ color = "#ff6e5a", mood: _mood = "idle", size = 120, onClick, onContextMenu }: PetSVGProps) {
  const [blink, setBlink] = useState(false);

  // Random blink every 3-6 seconds
  useEffect(() => {
    const schedule = () => {
      const delay = 3000 + Math.random() * 3000;
      return setTimeout(() => {
        setBlink(true);
        setTimeout(() => setBlink(false), 150);
        timerRef = schedule();
      }, delay);
    };
    let timerRef = schedule();
    return () => clearTimeout(timerRef);
  }, []);

  const eyeY = blink ? 42 : 38;
  const eyeH = blink ? 1 : 5;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 100 100"
      onClick={onClick}
      onContextMenu={(e) => { e.preventDefault(); onContextMenu?.(e); }}
      style={{ cursor: onClick ? "pointer" : undefined }}
      className="pet-svg"
    >
      <defs>
        <radialGradient id="bodyGrad" cx="40%" cy="35%" r="60%">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.4" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </radialGradient>
      </defs>

      {/* Cloud body — overlapping circles for fluffy look */}
      <g className="pet-body">
        {/* Main body */}
        <circle cx="50" cy="52" r="28" fill={color} opacity="1" />
        {/* Fluffy bumps */}
        <circle cx="32" cy="44" r="18" fill={color} opacity="0.95" />
        <circle cx="68" cy="44" r="18" fill={color} opacity="0.95" />
        <circle cx="40" cy="34" r="16" fill={color} opacity="0.92" />
        <circle cx="60" cy="34" r="16" fill={color} opacity="0.92" />
        {/* Highlight */}
        <circle cx="50" cy="52" r="28" fill="url(#bodyGrad)" />

        {/* Eyes */}
        <ellipse cx="42" cy={eyeY} rx="3.5" ry={eyeH} fill="#2d3748" className="pet-eye" />
        <ellipse cx="58" cy={eyeY} rx="3.5" ry={eyeH} fill="#2d3748" className="pet-eye" />
        {/* Eye shine */}
        {!blink && (
          <>
            <circle cx="43.5" cy="36" r="1.2" fill="white" opacity="0.8" />
            <circle cx="59.5" cy="36" r="1.2" fill="white" opacity="0.8" />
          </>
        )}

        {/* Mouth — tiny happy curve */}
        <path
          d="M 46 48 Q 50 52 54 48"
          fill="none"
          stroke="#2d3748"
          strokeWidth="1.2"
          strokeLinecap="round"
        />

        {/* Blush spots */}
        <circle cx="36" cy="46" r="4" fill="#ff9999" opacity="0.3" />
        <circle cx="64" cy="46" r="4" fill="#ff9999" opacity="0.3" />
      </g>

      {/* Tiny feet */}
      <g className="pet-feet">
        <ellipse cx="42" cy="78" rx="6" ry="3" fill={color} opacity="0.8" />
        <ellipse cx="58" cy="78" rx="6" ry="3" fill={color} opacity="0.8" />
      </g>
    </svg>
  );
}
