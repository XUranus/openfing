import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import { WifiOff, Clock, Activity, TrendingDown } from "lucide-react";
import type { OutageRecord } from "../types";
import GlassCard from "../components/GlassCard";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";

function formatDuration(secs: number): string {
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return `${h}h ${m}m`;
}

export default function Outages() {
  const { t } = useTranslation();
  const [outages, setOutages] = useState<OutageRecord[]>([]);
  const [loading, setLoading] = useState(true);

  const loadOutages = useCallback(async () => {
    try {
      setLoading(true);
      const data = await invoke<OutageRecord[]>("get_outage_history", { limit: 100 });
      setOutages(data);
    } catch (e) {
      console.error("Failed to load outage history:", e);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadOutages();
  }, [loadOutages]);

  const totalOutages = outages.length;
  const resolved = outages.filter((o) => o.up_timestamp != null);
  const avgDuration = resolved.length > 0
    ? resolved.reduce((s, o) => s + (o.duration_secs || 0), 0) / resolved.length
    : 0;
  const longestOutage = resolved.length > 0
    ? Math.max(...resolved.map((o) => o.duration_secs || 0))
    : 0;

  // Calculate uptime percentage over the last 30 days
  const now = Math.floor(Date.now() / 1000);
  const thirtyDaysAgo = now - 30 * 24 * 3600;
  const recentOutages = outages.filter((o) => o.down_timestamp >= thirtyDaysAgo);
  const totalDowntime = recentOutages.reduce((s, o) => s + (o.duration_secs || 0), 0);
  const uptimePercent = totalDowntime > 0
    ? Math.max(0, ((30 * 24 * 3600 - totalDowntime) / (30 * 24 * 3600)) * 100)
    : 100;

  return (
    <div className="outages-page">
      <header className="page-header">
        <h2><WifiOff size={18} /> {t("outages.title")}</h2>
      </header>

      {loading && <div className="loading">{t("common.loading")}</div>}

      {!loading && outages.length === 0 && (
        <div className="empty-state">
          <Activity size={40} />
          <p>{t("outages.noOutages")}</p>
        </div>
      )}

      <AnimatePresence>
        {outages.length > 0 && (
          <motion.div
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.4 }}
          >
            <div className="stats-grid" style={{ marginBottom: 20 }}>
              <GlassCard className="stat-card" index={0}>
                <div className="stat-info">
                  <TrendingDown size={18} />
                  <span className="stat-value">{totalOutages}</span>
                  <span className="stat-label">{t("outages.totalOutages")}</span>
                </div>
              </GlassCard>
              <GlassCard className="stat-card" index={1}>
                <div className="stat-info">
                  <Clock size={18} />
                  <span className="stat-value">{formatDuration(Math.round(avgDuration))}</span>
                  <span className="stat-label">{t("outages.avgDuration")}</span>
                </div>
              </GlassCard>
              <GlassCard className="stat-card" index={2}>
                <div className="stat-info">
                  <WifiOff size={18} />
                  <span className="stat-value">{formatDuration(longestOutage)}</span>
                  <span className="stat-label">{t("outages.longest")}</span>
                </div>
              </GlassCard>
              <GlassCard className="stat-card" index={3}>
                <div className="stat-info">
                  <Activity size={18} />
                  <span className="stat-value">{uptimePercent.toFixed(2)}%</span>
                  <span className="stat-label">{t("outages.uptime")}</span>
                </div>
              </GlassCard>
            </div>

            {/* Outage timeline visualization */}
            <div className="outage-timeline">
              {outages.slice(0, 20).map((outage, i) => (
                <motion.div
                  key={outage.down_timestamp}
                  className="outage-item"
                  initial={{ opacity: 0, x: -10 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{ delay: i * 0.03 }}
                >
                  <div className="outage-dot" />
                  <div className="outage-info">
                    <div className="outage-time">
                      {new Date(outage.down_timestamp * 1000).toLocaleString()}
                    </div>
                    <div className="outage-duration">
                      {outage.duration_secs != null
                        ? formatDuration(outage.duration_secs)
                        : t("outages.ongoing")}
                    </div>
                  </div>
                  {outage.duration_secs != null && (
                    <div
                      className="outage-bar"
                      style={{
                        width: `${Math.min(100, (outage.duration_secs / Math.max(longestOutage, 1)) * 100)}%`,
                      }}
                    />
                  )}
                </motion.div>
              ))}
            </div>

            <GlassTable
              columns={[
                {
                  key: "time",
                  header: t("outages.startTime"),
                  priority: 1,
                  render: (o) => new Date(o.down_timestamp * 1000).toLocaleString(),
                },
                {
                  key: "restored",
                  header: t("outages.restored"),
                  priority: 1,
                  render: (o) =>
                    o.up_timestamp
                      ? new Date(o.up_timestamp * 1000).toLocaleString()
                      : t("outages.ongoing"),
                },
                {
                  key: "duration",
                  header: t("outages.duration"),
                  priority: 1,
                  render: (o) =>
                    o.duration_secs != null
                      ? formatDuration(o.duration_secs)
                      : "—",
                },
              ] as Column<OutageRecord>[]}
              data={outages}
              rowKey={(o) => String(o.down_timestamp)}
            />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
