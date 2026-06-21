import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import { ArrowDown, ArrowUp, Clock, Activity, History } from "lucide-react";
import type { SpeedTestResult, SpeedTestEntry } from "../types";
import GlassCard from "../components/GlassCard";
import GlassTable from "../components/GlassTable";
import AnimatedNumber from "../components/AnimatedNumber";
import RadialGauge from "../components/RadialGauge";
import { useTranslation } from "../i18n";

export default function SpeedTest() {
  const { t } = useTranslation();
  const [result, setResult] = useState<SpeedTestResult | null>(null);
  const [testing, setTesting] = useState(false);
  const [, setProgress] = useState(0);
  const [history, setHistory] = useState<SpeedTestEntry[]>([]);
  const [error, setError] = useState<string | null>(null);

  async function runTest() {
    setTesting(true);
    setResult(null);
    setError(null);
    setProgress(0);

    // Simulate progress during test
    const progressInterval = setInterval(() => {
      setProgress((p) => Math.min(p + Math.random() * 15, 95));
    }, 300);

    try {
      const r = await invoke<SpeedTestResult>("speed_test");
      setProgress(100);
      setResult(r);
      loadHistory();
    } catch (e) {
      setError(String(e));
    } finally {
      clearInterval(progressInterval);
      setTesting(false);
    }
  }

  const loadHistory = useCallback(async () => {
    try {
      const h = await invoke<SpeedTestEntry[]>("get_speed_history", { limit: 20 });
      setHistory(h);
    } catch (e) {
      console.error("Failed to load speed history:", e);
    }
  }, []);

  useEffect(() => {
    loadHistory();
  }, [loadHistory]);

  const avgDownload = history.length > 0
    ? (history.reduce((s, h) => s + h.download_mbps, 0) / history.length).toFixed(1)
    : "—";
  const avgUpload = history.length > 0
    ? (history.reduce((s, h) => s + h.upload_mbps, 0) / history.length).toFixed(1)
    : "—";
  const bestPing = history.length > 0
    ? Math.min(...history.map((h) => h.ping_ms)).toFixed(1)
    : "—";

  return (
    <div className="speed-test">
      <header className="page-header">
        <h2>{t("speedTest.title")}</h2>
      </header>

      <div className="speed-hero" style={{ position: "relative" }}>
        {testing && (
          <>
            <motion.div
              className="radar-ripple"
              style={{
                position: "absolute",
                width: 180,
                height: 180,
                borderRadius: "50%",
                border: "1px solid rgba(91, 91, 246, 0.15)",
              }}
              animate={{ scale: [1, 2.5], opacity: [0.4, 0] }}
              transition={{ duration: 2, repeat: Infinity, ease: "easeOut" }}
            />
            <motion.div
              className="radar-ripple"
              style={{
                position: "absolute",
                width: 180,
                height: 180,
                borderRadius: "50%",
                border: "1px solid rgba(91, 91, 246, 0.1)",
              }}
              animate={{ scale: [1, 2.5], opacity: [0.3, 0] }}
              transition={{ duration: 2, repeat: Infinity, ease: "easeOut", delay: 0.6 }}
            />
            <motion.div
              className="radar-ripple"
              style={{
                position: "absolute",
                width: 180,
                height: 180,
                borderRadius: "50%",
                border: "1px solid rgba(91, 91, 246, 0.08)",
              }}
              animate={{ scale: [1, 2.5], opacity: [0.2, 0] }}
              transition={{ duration: 2, repeat: Infinity, ease: "easeOut", delay: 1.2 }}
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
              <>
                <Activity className="spin" size={28} />
                {t("speedTest.testing")}
              </>
            ) : (
              <>
                <Activity size={28} />
                {t("speedTest.startTest")}
              </>
            )}
          </motion.button>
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
            </GlassCard>
            <GlassCard className="speed-card main" index={1}>
              <ArrowUp size={20} className="upload-icon" />
              <div className="speed-value">
                <AnimatedNumber value={result.upload_mbps} decimals={1} className="speed-value" />
              </div>
              <div className="speed-unit">{t("speedTest.mbpsUpload")}</div>
            </GlassCard>
            <GlassCard className="speed-card" index={2}>
              <Clock size={18} />
              <div className="speed-value">{result.ping_ms.toFixed(1)}</div>
              <div className="speed-unit">{t("speedTest.msPing")}</div>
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
          <h3>
            <History size={16} /> {t("speedTest.speedHistory")}
          </h3>
          <div className="stats-grid">
            <GlassCard className="stat-card" index={0}>
              <div className="stat-info">
                <span className="stat-value">{avgDownload}</span>
                <span className="stat-label">{t("speedTest.avgDownload")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={1}>
              <div className="stat-info">
                <span className="stat-value">{avgUpload}</span>
                <span className="stat-label">{t("speedTest.avgUpload")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={2}>
              <div className="stat-info">
                <span className="stat-value">{bestPing}</span>
                <span className="stat-label">{t("speedTest.bestPing")}</span>
              </div>
            </GlassCard>
            <GlassCard className="stat-card" index={3}>
              <div className="stat-info">
                <span className="stat-value">{history.length}</span>
                <span className="stat-label">{t("speedTest.testsRun")}</span>
              </div>
            </GlassCard>
          </div>

          <div className="speed-chart">
            <div className="speed-chart-bars">
              {(() => {
                const maxDl = Math.max(...history.map((x) => x.download_mbps));
                const maxUl = Math.max(...history.map((x) => x.upload_mbps));
                const max = Math.max(maxDl, maxUl, 1);
                return history.slice(0, 15).reverse().map((h) => (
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
                      {new Date(h.timestamp * 1000).toLocaleDateString(undefined, {
                        month: "short",
                        day: "numeric",
                      })}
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

          <GlassTable headers={[t("table.date"), t("table.download"), t("table.upload"), t("table.ping"), "Jitter", "Server"]}>
            {history.map((h) => (
              <tr key={h.id}>
                <td>{new Date(h.timestamp * 1000).toLocaleString()}</td>
                <td>{h.download_mbps.toFixed(1)} Mbps</td>
                <td>{h.upload_mbps.toFixed(1)} Mbps</td>
                <td>{h.ping_ms.toFixed(1)} ms</td>
                <td>{h.jitter_ms.toFixed(1)} ms</td>
                <td>{h.server || "—"}</td>
              </tr>
            ))}
          </GlassTable>
        </div>
      )}
    </div>
  );
}
