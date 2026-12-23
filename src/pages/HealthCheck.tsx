import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  Heart,
  Activity,
  AlertTriangle,
  CheckCircle,
  Shield,
  Globe,
  Wifi,
  Server,
  RefreshCw,
} from "lucide-react";
import type { NetworkHealthReport, NetworkQualityScore } from "../types";
import { useTranslation } from "../i18n";

function ScoreGauge({ score, label }: { score: number; label: string }) {
  const color =
    score >= 80 ? "var(--success)" : score >= 50 ? "var(--warning)" : "var(--danger)";

  return (
    <div className="score-gauge">
      <svg viewBox="0 0 120 120" width="140" height="140">
        <circle
          cx="60"
          cy="60"
          r="50"
          fill="none"
          stroke="var(--bg-tertiary)"
          strokeWidth="10"
        />
        <circle
          cx="60"
          cy="60"
          r="50"
          fill="none"
          stroke={color}
          strokeWidth="10"
          strokeDasharray={`${(score / 100) * 314} 314`}
          strokeLinecap="round"
          transform="rotate(-90 60 60)"
        />
        <text
          x="60"
          y="55"
          textAnchor="middle"
          dominantBaseline="central"
          fontSize="28"
          fontWeight="bold"
          fill="var(--text-primary)"
        >
          {score}
        </text>
        <text
          x="60"
          y="78"
          textAnchor="middle"
          fontSize="12"
          fill="var(--text-secondary)"
        >
          {label}
        </text>
      </svg>
    </div>
  );
}

export default function HealthCheck() {
  const { t } = useTranslation();
  const [report, setReport] = useState<NetworkHealthReport | null>(null);
  const [quality, setQuality] = useState<NetworkQualityScore | null>(null);
  const [loading, setLoading] = useState(false);
  const [qualityLoading, setQualityLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function runCheck() {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<NetworkHealthReport>("network_health_check");
      setReport(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function runQualityCheck() {
    setQualityLoading(true);
    setError(null);
    try {
      const q = await invoke<NetworkQualityScore>("get_network_quality_score");
      setQuality(q);
    } catch (e) {
      setError(String(e));
    } finally {
      setQualityLoading(false);
    }
  }

  return (
    <div className="page">
      <div className="page-header">
        <h2>
          <Heart size={18} /> {t("health.title")}
        </h2>
        <button className="btn btn-primary" onClick={runCheck} disabled={loading}>
          <RefreshCw size={16} className={loading ? "spin" : ""} />
          {loading ? t("health.checking") : t("health.runCheck")}
        </button>
      </div>

      {error && <div className="error-banner">{error}</div>}

      {/* Network Quality Score */}
      <div style={{ marginBottom: 16 }}>
        <button
          className="btn btn-secondary"
          onClick={runQualityCheck}
          disabled={qualityLoading}
          style={{ marginBottom: 12 }}
        >
          {qualityLoading ? (
            <><RefreshCw size={14} className="spin" /> {t("health.qualityChecking")}</>
          ) : (
            <><Activity size={14} /> {t("health.runQualityCheck")}</>
          )}
        </button>

        {quality && (
          <motion.div
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
          >
            <div style={{ display: "grid", gridTemplateColumns: "1fr 2fr", gap: 16, marginBottom: 16 }}>
              <div style={{ textAlign: "center" }}>
                <ScoreGauge score={quality.score} label={quality.grade} />
                <div style={{ marginTop: 8, fontWeight: 600 }}>{t("health.qualityScore")}</div>
              </div>
              <div>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                  {[
                    { label: t("health.latency"), score: quality.latency_score, value: `${quality.latency_ms.toFixed(0)}ms` },
                    { label: t("health.jitter"), score: quality.jitter_score, value: `${quality.jitter_ms.toFixed(0)}ms` },
                    { label: t("health.packetLoss"), score: quality.packet_loss_score, value: `${quality.packet_loss_pct.toFixed(1)}%` },
                    { label: t("health.speed"), score: quality.speed_score, value: `${quality.download_mbps.toFixed(0)} Mbps` },
                  ].map((dim) => (
                    <div key={dim.label} style={{ padding: "8px 12px", borderRadius: 8, background: "rgba(255,255,255,0.03)" }}>
                      <div style={{ display: "flex", justifyContent: "space-between", fontSize: "0.75rem", opacity: 0.7 }}>
                        <span>{dim.label}</span>
                        <span style={{ color: dim.score >= 70 ? "var(--success)" : dim.score >= 40 ? "var(--warning)" : "var(--danger)" }}>
                          {dim.score}/100
                        </span>
                      </div>
                      <div style={{ fontSize: "1rem", fontWeight: 600 }}>{dim.value}</div>
                    </div>
                  ))}
                </div>
                {quality.recommendations.length > 0 && (
                  <div style={{ marginTop: 12 }}>
                    {quality.recommendations.map((rec, i) => (
                      <div key={i} style={{ display: "flex", alignItems: "flex-start", gap: 6, fontSize: "0.8rem", marginBottom: 4 }}>
                        <AlertTriangle size={14} style={{ color: "var(--warning)", flexShrink: 0, marginTop: 2 }} />
                        <span>{rec}</span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          </motion.div>
        )}
      </div>

      {!report && !loading && (
        <div className="empty-state">
          <Heart size={48} />
          <p>{t("health.emptyMessage")}</p>
          <p className="text-secondary">
            {t("health.emptyHint")}
          </p>
        </div>
      )}

      {report && (
        <>
          <div className="health-score-section">
            <ScoreGauge score={report.overall_score} label={report.overall_score >= 80 ? t("health.good") : report.overall_score >= 50 ? t("health.fair") : t("health.poor")} />
            <div className="health-score-details">
              <h3>{t("health.overallScore")}</h3>
              <p className="text-secondary">
                {t("health.scoreDescription")}
              </p>
            </div>
          </div>

          <div className="stats-grid">
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0 }}
            >
              <div className="kpi-icon">
                {report.gateway_reachable ? (
                  <CheckCircle size={16} style={{ color: "var(--success)" }} />
                ) : (
                  <AlertTriangle size={16} style={{ color: "var(--danger)" }} />
                )}
              </div>
              <div className="kpi-body">
                <span className="kpi-value">
                  {report.gateway_reachable ? t("health.reachable") : t("health.unreachable")}
                </span>
                <span className="kpi-label">
                  {t("health.gateway")}
                  {report.gateway_latency_ms !== null &&
                    ` (${report.gateway_latency_ms.toFixed(1)}ms)`}
                </span>
              </div>
            </motion.div>

            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.06 }}
            >
              <div className="kpi-icon">
                <Activity size={16} style={{ color: "var(--info)" }} />
              </div>
              <div className="kpi-body">
                <span className="kpi-value">{report.internet_latency_ms.toFixed(1)} ms</span>
                <span className="kpi-label">{t("health.internetLatency")}</span>
              </div>
            </motion.div>

            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.12 }}
            >
              <div className="kpi-icon">
                <Wifi size={16} style={{ color: "var(--info)" }} />
              </div>
              <div className="kpi-body">
                <span className="kpi-value">{report.internet_jitter_ms.toFixed(1)} ms</span>
                <span className="kpi-label">{t("health.jitter")}</span>
              </div>
            </motion.div>

            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.18 }}
            >
              <div className="kpi-icon">
                {report.packet_loss_pct < 1 ? (
                  <CheckCircle size={16} style={{ color: "var(--success)" }} />
                ) : (
                  <AlertTriangle size={16} style={{ color: "var(--warning)" }} />
                )}
              </div>
              <div className="kpi-body">
                <span className="kpi-value">{report.packet_loss_pct.toFixed(1)}%</span>
                <span className="kpi-label">{t("health.packetLoss")}</span>
              </div>
            </motion.div>

            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.24 }}
            >
              <div className="kpi-icon">
                <Globe size={16} style={{ color: "var(--info)" }} />
              </div>
              <div className="kpi-body">
                <span className="kpi-value">{report.dns_latency_ms.toFixed(1)} ms</span>
                <span className="kpi-label">{t("health.dnsLatency")}</span>
              </div>
            </motion.div>

            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.30 }}
            >
              <div className="kpi-icon">
                <Server size={16} style={{ color: "var(--info)" }} />
              </div>
              <div className="kpi-body">
                <span className="kpi-value">{report.mtu_bytes || "—"}</span>
                <span className="kpi-label">{t("health.mtu")}</span>
              </div>
            </motion.div>
          </div>

          {report.dns_leak_detected && (
            <div className="error-banner">
              <Shield size={16} />
              {t("health.dnsLeak")}
            </div>
          )}

          {report.recommendations.length > 0 && (
            <div className="health-recommendations">
              <h3>{t("health.recommendations")}</h3>
              <ul>
                {report.recommendations.map((rec, i) => (
                  <motion.li
                    key={i}
                    className="health-rec-item"
                    initial={{ opacity: 0, x: -8 }}
                    animate={{ opacity: 1, x: 0 }}
                    transition={{ delay: i * 0.05 }}
                  >
                    <AlertTriangle
                      size={14}
                      style={{ color: "var(--warning)", flexShrink: 0 }}
                    />
                    {rec}
                  </motion.li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </div>
  );
}
