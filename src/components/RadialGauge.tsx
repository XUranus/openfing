import { useEffect } from "react";
import { motion, useSpring, useTransform } from "framer-motion";
import AnimatedNumber from "./AnimatedNumber";

interface RadialGaugeProps {
  value: number;
  max: number;
  label?: string;
  unit?: string;
  size?: number;
  strokeWidth?: number;
  color?: string;
}

export default function RadialGauge({
  value,
  max,
  label = "",
  unit = "",
  size = 200,
  strokeWidth = 10,
  color = "var(--accent)",
}: RadialGaugeProps) {
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const progress = Math.min(value / max, 1);

  const springProgress = useSpring(0, { stiffness: 60, damping: 20 });
  const strokeOffset = useTransform(springProgress, (p) => circumference * (1 - p));

  useEffect(() => {
    springProgress.set(progress);
  }, [progress, springProgress]);

  return (
    <div className="gauge-container" style={{ width: size, height: size }}>
      <svg
        className="gauge-svg"
        width={size}
        height={size}
        viewBox={`0 0 ${size} ${size}`}
      >
        <circle
          className="gauge-track"
          cx={size / 2}
          cy={size / 2}
          r={radius}
          strokeWidth={strokeWidth}
        />
        <motion.circle
          className="gauge-fill"
          cx={size / 2}
          cy={size / 2}
          r={radius}
          strokeWidth={strokeWidth}
          strokeDasharray={circumference}
          style={{ strokeDashoffset: strokeOffset }}
          stroke={color}
        />
      </svg>
      <div className="gauge-center">
        <div className="gauge-value">
          <AnimatedNumber value={value} decimals={1} />
        </div>
        {unit && <div className="gauge-label">{unit}</div>}
        {label && <div className="gauge-label" style={{ marginTop: 2 }}>{label}</div>}
      </div>
    </div>
  );
}
