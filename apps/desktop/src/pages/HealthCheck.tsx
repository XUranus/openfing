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
import type { NetworkHealthReport } from "../types";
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
  const [loading, setLoading] = useState(false);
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
