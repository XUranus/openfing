import { type ReactNode } from "react";
import { motion } from "framer-motion";
import { TrendingDown, TrendingUp } from "lucide-react";
import AnimatedNumber from "./AnimatedNumber";
import Sparkline from "./Sparkline";

interface KpiCardProps {
  icon: ReactNode;
  value: number;
  label: string;
  iconClass?: string;
  trend?: { value: number; direction: "up" | "down" };
  sparklineData?: number[];
  suffix?: string;
  decimals?: number;
  index?: number;
}

export default function KpiCard({
  icon,
  value,
  label,
  iconClass = "",
  trend,
  sparklineData,
  suffix = "",
  decimals = 0,
  index = 0,
}: KpiCardProps) {
  return (
    <motion.div
      className="kpi-card"
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.28, delay: index * 0.06, ease: [0.25, 0.1, 0.25, 1] }}
    >
      <div className={`kpi-icon ${iconClass}`}>{icon}</div>
      <div className="kpi-body">
        <div className="kpi-value">
          <AnimatedNumber value={value} decimals={decimals} suffix={suffix} />
        </div>
        <div className="kpi-label">{label}</div>
        {trend && (
          <div className={`kpi-trend ${trend.direction}`}>
            {trend.direction === "up" ? <TrendingUp size={12} /> : <TrendingDown size={12} />} {trend.value}%
          </div>
        )}
      </div>
      {sparklineData && sparklineData.length > 1 && (
        <div className="kpi-sparkline">
          <Sparkline data={sparklineData} width={64} height={24} />
        </div>
      )}
    </motion.div>
  );
}
