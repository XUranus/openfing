import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import { ArrowDown, ArrowUp, Clock, Activity, History, TrendingUp, TrendingDown, Minus, Trophy, AlertTriangle } from "lucide-react";
import type { SpeedTestResult, SpeedTestEntry } from "../types";
import GlassCard from "../components/GlassCard";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import AnimatedNumber from "../components/AnimatedNumber";
import RadialGauge from "../components/RadialGauge";
import { useTranslation } from "../i18n";

type TimeFilter = "all" | "24h" | "7d" | "30d";

function TrendIndicator({ current, avg }: { current: number; avg: number }) {
  if (avg === 0) return null;
  const diff = ((current - avg) / avg) * 100;
  if (Math.abs(diff) < 5) {
    return <span style={{ display: "inline-flex", alignItems: "center", gap: 2, fontSize: "0.7rem", opacity: 0.6 }}><Minus size={12} /> ~</span>;
  }
  const isUp = diff > 0;
  return (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 2, fontSize: "0.7rem", color: isUp ? "var(--success)" : "var(--danger)" }}>
      {isUp ? <TrendingUp size={12} /> : <TrendingDown size={12} />}
      {diff > 0 ? "+" : ""}{diff.toFixed(0)}%
    </span>
  );
}

function MiniLineChart({ data, color, height = 40 }: { data: number[]; color: string; height?: number }) {
  if (data.length === 0) return null;
  // Single point: render a dot at center
  if (data.length === 1) {
    return (
      <svg width="100%" height={height} viewBox={`0 0 100 ${height}`} preserveAspectRatio="none" style={{ display: "block" }}>
        <circle cx={50} cy={height / 2} r={3} fill={color} />
      </svg>
    );
  }
  const max = Math.max(...data);
  const min = Math.min(...data);
  const range = max - min || 1;
  const w = 100;
  const points = data.map((v, i) => {
    const x = (i / (data.length - 1)) * w;
    const y = height - ((v - min) / range) * (height - 4) - 2;
    return `${x},${y}`;
  }).join(" ");

  return (
    <svg width="100%" height={height} viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" style={{ display: "block" }}>
      <polyline
        fill="none"
        stroke={color}
        strokeWidth={1.5}
        strokeLinejoin="round"
        strokeLinecap="round"
        points={points}
      />
      {/* Area fill */}
      <polygon
        fill={color}
        opacity={0.1}
        points={`0,${height} ${points} ${w},${height}`}
      />
    </svg>
  );
}

export default function SpeedTest() {
  const { t } = useTranslation();
  const [result, setResult] = useState<SpeedTestResult | null>(null);
  const [testing, setTesting] = useState(false);
  const [, setProgress] = useState(0);
  const [history, setHistory] = useState<SpeedTestEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [timeFilter, setTimeFilter] = useState<TimeFilter>("all");

  async function runTest() {
    setTesting(true);
    setResult(null);
    setError(null);
    setProgress(0);

    const progressInterval = setInterval(() => {
      setProgress((p) => Math.min(p + Math.random() * 15, 95));
    }, 300);

    try {
      const r = await invoke<SpeedTestResult>("speed_test");
      setProgress(100);
      setResult(r);
      loadHistory();
    } catch (e) {
      const msg = String(e);
      if (!msg.includes("cancelled")) {
        setError(msg);
      }
    } finally {
      clearInterval(progressInterval);
      setTesting(false);
    }
  }

  const loadHistory = useCallback(async () => {
    try {
      const h = await invoke<SpeedTestEntry[]>("get_speed_history", { limit: 100 });
      setHistory(h);
    } catch (e) {
      console.error("Failed to load speed history:", e);
    }
  }, []);

  useEffect(() => { loadHistory(); }, [loadHistory]);

  // Filter history by time
  const filteredHistory = history.filter((h) => {
    if (timeFilter === "all") return true;
    const now = Date.now() / 1000;
    const cutoff = timeFilter === "24h" ? 86400 : timeFilter === "7d" ? 604800 : 2592000;
    return now - h.timestamp < cutoff;
  });

  const sortedHistory = [...filteredHistory].sort((a, b) => a.timestamp - b.timestamp);

  const avgDownload = filteredHistory.length > 0
    ? filteredHistory.reduce((s, h) => s + h.download_mbps, 0) / filteredHistory.length
    : 0;
  const avgUpload = filteredHistory.length > 0
    ? filteredHistory.reduce((s, h) => s + h.upload_mbps, 0) / filteredHistory.length
    : 0;
  const avgPing = filteredHistory.length > 0
    ? filteredHistory.reduce((s, h) => s + h.ping_ms, 0) / filteredHistory.length
    : 0;

  const bestDownload = filteredHistory.length > 0 ? Math.max(...filteredHistory.map((h) => h.download_mbps)) : 0;
  const worstDownload = filteredHistory.length > 0 ? Math.min(...filteredHistory.map((h) => h.download_mbps)) : 0;
  const bestPing = filteredHistory.length > 0 ? Math.min(...filteredHistory.map((h) => h.ping_ms)) : 0;

  const dlData = sortedHistory.map((h) => h.download_mbps);
  const ulData = sortedHistory.map((h) => h.upload_mbps);
  const pingData = sortedHistory.map((h) => h.ping_ms);

  return (
    <div className="speed-test">
      <header className="page-header">
        <h2>{t("speedTest.title")}</h2>
      </header>

      <div className="speed-hero" style={{ position: "relative" }}>
        {testing && (
          <>
            <motion.div
              
              style={{ position: "absolute", width: 180, height: 180, borderRadius: "50%", border: "1px solid rgba(91, 91, 246, 0.15)" }}
              animate={{ scale: [1, 2.5], opacity: [0.4, 0] }}
              transition={{ duration: 2, repeat: Infinity, ease: "easeOut" }}
            />
            <motion.div
              
              style={{ position: "absolute", width: 180, height: 180, borderRadius: "50%", border: "1px solid rgba(91, 91, 246, 0.1)" }}
              animate={{ scale: [1, 2.5], opacity: [0.3, 0] }}
              transition={{ duration: 2, repeat: Infinity, ease: "easeOut", delay: 0.6 }}
            />
          </>
        )}

        {result && !testing ? (
          <RadialGauge
            value={result.download_mbps}
            max={Math.max(result.download_mbps * 1.3, 100)}
            unit="Mbps"
            label="Download"
            size={220}
            strokeWidth={12}
          />
        ) : (
          <motion.button
            className={`btn btn-speed ${testing ? "testing" : ""}`}
            onClick={runTest}
            disabled={testing}
            whileHover={{ scale: testing ? 1 : 1.04 }}
            whileTap={{ scale: 0.97 }}
          >
            {testing ? (
              <><Activity className="spin" size={28} /> {t("speedTest.testing")}</>
            ) : (
              <><Activity size={28} /> {t("speedTest.startTest")}</>
            )}
          </motion.button>
        )}
        {testing && (
          <button
            className="btn btn-secondary"
            style={{ marginLeft: 16, alignSelf: "center" }}
            onClick={() => { void invoke("cancel_speed_test").catch(() => {}); }}
          >
            {t("common.cancel")}
          </button>
        )}
      </div>

      {error && (
        <div className="error-banner" style={{ marginBottom: 14 }}>{error}</div>
      )}

      <AnimatePresence>
        {result && !testing && (
          <motion.div
            className="speed-results"
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.4, delay: 0.1 }}
          >
            <GlassCard className="speed-card main" index={0}>
              <ArrowDown size={20} className="download-icon" />
              <div className="speed-value">
                <AnimatedNumber value={result.download_mbps} decimals={1} className="speed-value" />
              </div>
              <div className="speed-unit">{t("speedTest.mbpsDownload")}</div>
              {avgDownload > 0 && <TrendIndicator current={result.download_mbps} avg={avgDownload} />}
            </GlassCard>
            <GlassCard className="speed-card main" index={1}>
              <ArrowUp size={20} className="upload-icon" />
              <div className="speed-value">
                <AnimatedNumber value={result.upload_mbps} decimals={1} className="speed-value" />
              </div>
              <div className="speed-unit">{t("speedTest.mbpsUpload")}</div>
              {avgUpload > 0 && <TrendIndicator current={result.upload_mbps} avg={avgUpload} />}
            </GlassCard>
            <GlassCard className="speed-card" index={2}>
              <Clock size={18} />
              <div className="speed-value">{result.ping_ms.toFixed(1)}</div>
              <div className="speed-unit">{t("speedTest.msPing")}</div>
              {avgPing > 0 && <TrendIndicator current={avgPing} avg={result.ping_ms} />}
            </GlassCard>
            <GlassCard className="speed-card" index={3}>
              <Activity size={18} />
              <div className="speed-value">{result.jitter_ms.toFixed(1)}</div>
              <div className="speed-unit">{t("speedTest.msJitter")}</div>
            </GlassCard>
            <div className="speed-server">
              {t("speedTest.server", { server: result.server })}
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {history.length > 0 && (
        <div className="speed-history">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 12 }}>
            <h3 style={{ display: "flex", alignItems: "center", gap: 6, margin: 0 }}>
              <History size={16} /> {t("speedTest.speedHistory")}
            </h3>
            <div style={{ display: "flex", gap: 4 }}>
              {(["all", "24h", "7d", "30d"] as TimeFilter[]).map((f) => (
                <button
                  key={f}
                  className={`btn btn-sm ${timeFilter === f ? "btn-primary" : "btn-secondary"}`}
                  style={{ padding: "4px 10px", fontSize: "0.7rem" }}
                  onClick={() => setTimeFilter(f)}
                >
                  {f === "all" ? t("common.all") : f}
                </button>
              ))}
            </div>
          </div>

          {/* Stats Cards */}
          <div className="stats-grid">
            <GlassCard className="stat-card" index={0}>
              <div className="stat-info">
                <span className="stat-value">{avgDownload.toFixed(1)}</span>
                <span className="stat-label">{t("speedTest.avgDownload")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={1}>
              <div className="stat-info">
                <span className="stat-value">{avgUpload.toFixed(1)}</span>
                <span className="stat-label">{t("speedTest.avgUpload")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={2}>
              <div className="stat-info">
                <span className="stat-value">{bestPing.toFixed(1)}</span>
                <span className="stat-label">{t("speedTest.bestPing")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={3}>
              <div className="stat-info">
                <span className="stat-value">{filteredHistory.length}</span>
                <span className="stat-label">{t("speedTest.testsRun")}</span>
              </div>
            </GlassCard>
          </div>

          {/* Best / Worst Stats */}
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, marginBottom: 16 }}>
            <div style={{ padding: "8px 12px", borderRadius: 8, background: "rgba(74,222,128,0.08)", display: "flex", alignItems: "center", gap: 8 }}>
              <Trophy size={16} style={{ color: "var(--success)" }} />
              <div>
                <div style={{ fontSize: "0.65rem", opacity: 0.6 }}>{t("speedTest.bestEver")}</div>
                <div style={{ fontWeight: 600, color: "var(--success)" }}>{bestDownload.toFixed(1)} Mbps</div>
              </div>
            </div>
            <div style={{ padding: "8px 12px", borderRadius: 8, background: "rgba(239,68,68,0.08)", display: "flex", alignItems: "center", gap: 8 }}>
              <AlertTriangle size={16} style={{ color: "var(--danger)" }} />
              <div>
                <div style={{ fontSize: "0.65rem", opacity: 0.6 }}>{t("speedTest.worstEver")}</div>
                <div style={{ fontWeight: 600, color: "var(--danger)" }}>{worstDownload.toFixed(1)} Mbps</div>
              </div>
            </div>
          </div>

          {/* Trend Line Charts */}
          {sortedHistory.length >= 2 && (
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 12, marginBottom: 16 }}>
              <GlassCard index={0}>
                <div style={{ fontSize: "0.7rem", opacity: 0.6, marginBottom: 4 }}>{t("speedTest.downloadTrend")}</div>
                <MiniLineChart data={dlData} color="var(--accent)" />
              </GlassCard>
              <GlassCard index={1}>
                <div style={{ fontSize: "0.7rem", opacity: 0.6, marginBottom: 4 }}>{t("speedTest.uploadTrend")}</div>
                <MiniLineChart data={ulData} color="var(--success)" />
              </GlassCard>
              <GlassCard index={2}>
                <div style={{ fontSize: "0.7rem", opacity: 0.6, marginBottom: 4 }}>{t("speedTest.pingTrend")}</div>
                <MiniLineChart data={pingData} color="var(--warning)" />
              </GlassCard>
            </div>
          )}

          {/* Bar Chart */}
          <div className="speed-chart">
            <div className="speed-chart-bars">
              {(() => {
                const maxDl = Math.max(...filteredHistory.map((x) => x.download_mbps));
                const maxUl = Math.max(...filteredHistory.map((x) => x.upload_mbps));
                const max = Math.max(maxDl, maxUl, 1);
                return filteredHistory.slice(0, 15).sort((a, b) => a.timestamp - b.timestamp).map((h) => (
                  <div key={h.id} className="speed-chart-col">
                    <div className="speed-chart-bars-inner">
                      <div
                        className="speed-bar download"
                        style={{ height: `${(h.download_mbps / max) * 100}%` }}
                        title={`Download: ${h.download_mbps.toFixed(1)} Mbps`}
                      />
                      <div
                        className="speed-bar upload"
                        style={{ height: `${(h.upload_mbps / max) * 100}%` }}
                        title={`Upload: ${h.upload_mbps.toFixed(1)} Mbps`}
                      />
                    </div>
                    <div className="speed-chart-label">
                      {new Date(h.timestamp * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" })}
                    </div>
                  </div>
                ));
              })()}
            </div>
            <div className="speed-chart-legend">
              <span className="legend-item">
                <span className="legend-dot" style={{ background: "var(--accent)" }} />
                {t("table.download")}
              </span>
              <span className="legend-item">
                <span className="legend-dot" style={{ background: "var(--success)" }} />
                {t("table.upload")}
              </span>
            </div>
          </div>

          {/* Table */}
          <GlassTable
            columns={[
              { key: "date", header: t("table.date"), priority: 1, render: (h) => new Date(h.timestamp * 1000).toLocaleString() },
              { key: "download", header: t("table.download"), priority: 1, render: (h) => `${h.download_mbps.toFixed(1)} Mbps` },
              { key: "upload", header: t("table.upload"), priority: 1, render: (h) => `${h.upload_mbps.toFixed(1)} Mbps` },
              { key: "ping", header: t("table.ping"), priority: 2, render: (h) => `${h.ping_ms.toFixed(1)} ms` },
              { key: "jitter", header: "Jitter", priority: 3, render: (h) => `${h.jitter_ms.toFixed(1)} ms` },
              { key: "server", header: "Server", priority: 3, render: (h) => h.server || "—" },
            ] as Column<SpeedTestEntry>[]}
            data={filteredHistory.sort((a, b) => b.timestamp - a.timestamp)}
            rowKey={(h) => String(h.id)}
          />
        </div>
      )}
    </div>
  );
}
