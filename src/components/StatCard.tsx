import type { ReactNode } from "react";
import AnimatedNumber from "./AnimatedNumber";
import GlassCard from "./GlassCard";

interface StatCardProps {
  icon: ReactNode;
  value: number;
  label: string;
  iconClass?: string;
  valueClass?: string;
  index?: number;
}

export default function StatCard({ icon, value, label, iconClass = "", valueClass = "", index = 0 }: StatCardProps) {
  return (
    <GlassCard className="stat-card" index={index}>
      <div className={`stat-icon ${iconClass}`}>
        {icon}
      </div>
      <div className="stat-info">
        <AnimatedNumber value={value} className={`stat-value ${valueClass}`} />
        <span className="stat-label">{label}</span>
      </div>
    </GlassCard>
  );
}
