import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  Lightbulb,
  RefreshCw,
  Shield,
  Activity,
  Wifi,
  Zap,
  AlertTriangle,
  Info,
  CheckCircle,
  BarChart3,
} from "lucide-react";
import type { Insight } from "../types";
import { useTranslation } from "../i18n";

function CategoryIcon({ category }: { category: string }) {
  switch (category) {
    case "Security":
      return <Shield size={16} style={{ color: "var(--danger)" }} />;
    case "Performance":
      return <Activity size={16} style={{ color: "var(--info)" }} />;
    case "Reliability":
      return <Wifi size={16} style={{ color: "var(--warning)" }} />;
    case "Optimization":
      return <Zap size={16} style={{ color: "var(--success)" }} />;
    default:
      return <Info size={16} />;
  }
}

function SeverityBadge({ severity }: { severity: string }) {
  const { t } = useTranslation();
  const colors: Record<string, { bg: string; text: string }> = {
    Critical: { bg: "#7f1d1d", text: "#fca5a5" },
    Warning: { bg: "#92400e", text: "#fcd34d" },
    Suggestion: { bg: "#1e3a5f", text: "#93c5fd" },
    Info: { bg: "#1a1a24", text: "#9898b0" },
  };
  const severityLabels: Record<string, string> = {
    Critical: t("insights.critical"),
    Warning: t("insights.warning"),
    Suggestion: t("insights.suggestion"),
    Info: t("insights.info"),
  };
  const c = colors[severity] || colors.Info;
  const label = severityLabels[severity] || severity;
  return (
    <span
      style={{
        background: c.bg,
        color: c.text,
        padding: "1px 8px",
        borderRadius: 10,
        fontSize: 11,
        fontWeight: 500,
      }}
    >
      {label}
    </span>
  );
}

function SeverityIcon({ severity }: { severity: string }) {
  switch (severity) {
    case "Critical":
    case "Warning":
      return <AlertTriangle size={16} style={{ color: "var(--warning)" }} />;
    case "Suggestion":
      return <Lightbulb size={16} style={{ color: "var(--info)" }} />;
    default:
      return <Info size={16} style={{ color: "var(--text-secondary)" }} />;
  }
}

export default function Insights() {
  const { t } = useTranslation();
  const [insights, setInsights] = useState<Insight[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<string>("all");
  const [hasScanned, setHasScanned] = useState(false);

  const loadInsights = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<Insight[]>("get_network_insights");
      setInsights(result);
      setHasScanned(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadInsights();
  }, [loadInsights]);

  const filtered =
    filter === "all"
      ? insights
      : insights.filter((i) => i.category === filter);

  const criticalCount = insights.filter((i) => i.severity === "Critical").length;
  const warningCount = insights.filter((i) => i.severity === "Warning").length;
  const suggestionCount = insights.filter((i) => i.severity === "Suggestion").length;

  return (
    <div className="page">
      <div className="page-header">
        <h2>
          <Lightbulb size={18} /> {t("insights.title")}
        </h2>
        <button className="btn btn-secondary" onClick={loadInsights} disabled={loading}>
          <RefreshCw size={16} className={loading ? "spin" : ""} />
          {t("common.refresh")}
        </button>
      </div>

      {error && <div className="error-banner">{error}</div>}

      {insights.length > 0 && (
        <div className="stats-grid">
          <div className="kpi-card">
            <div className="kpi-icon"><BarChart3 size={16} /></div>
            <div className="kpi-body">
              <div className="kpi-value">{insights.length}</div>
              <div className="kpi-label">{t("insights.totalInsights")}</div>
            </div>
          </div>
          <div className="kpi-card">
            <div className="kpi-icon"><AlertTriangle size={16} style={{ color: "var(--danger)" }} /></div>
            <div className="kpi-body">
              <div className="kpi-value" style={{ color: "var(--danger)" }}>{criticalCount}</div>
              <div className="kpi-label">{t("insights.critical")}</div>
            </div>
          </div>
          <div className="kpi-card">
            <div className="kpi-icon warning"><AlertTriangle size={16} /></div>
            <div className="kpi-body">
              <div className="kpi-value" style={{ color: "var(--warning)" }}>{warningCount}</div>
              <div className="kpi-label">{t("insights.warnings")}</div>
            </div>
          </div>
          <div className="kpi-card">
            <div className="kpi-icon"><Lightbulb size={16} /></div>
            <div className="kpi-body">
              <div className="kpi-value">{suggestionCount}</div>
              <div className="kpi-label">{t("insights.suggestions")}</div>
            </div>
          </div>
        </div>
      )}

      <div className="timeline-filters" style={{ marginBottom: 16 }}>
        {(["all", "Security", "Performance", "Reliability", "Optimization"] as const).map((f) => {
          const labels: Record<string, string> = {
            all: t("common.all"),
            Security: t("insights.security"),
            Performance: t("insights.performance"),
            Reliability: t("insights.reliability"),
            Optimization: t("insights.optimization"),
          };
          return (
            <button
              key={f}
              className={`btn btn-sm ${filter === f ? "btn-primary" : "btn-ghost"}`}
              onClick={() => setFilter(f)}
            >
              {labels[f] || f}
            </button>
          );
        })}
      </div>

      {!loading && insights.length === 0 && (
        <div className="empty-state">
          <CheckCircle size={48} style={{ color: "var(--success)" }} />
          <h3>{hasScanned ? t("insights.healthy") : t("insights.noInsights")}</h3>
          <p className="text-secondary">
            {hasScanned
              ? t("insights.healthyHint")
              : t("insights.noInsightsHint")}
          </p>
        </div>
      )}

      <div className="insights-list">
        {filtered.map((insight, i) => (
          <motion.div
            key={`${insight.category}-${insight.title}`}
            className={`insight-card insight-${insight.severity.toLowerCase()}`}
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ delay: i * 0.05, duration: 0.25 }}
          >
            <div className="insight-header">
              <div className="insight-icon">
                <CategoryIcon category={insight.category} />
              </div>
              <div className="insight-title">
                <SeverityIcon severity={insight.severity} />
                {insight.title}
              </div>
              <div className="insight-badges">
                <SeverityBadge severity={insight.severity} />
                <span className="badge">{insight.category}</span>
              </div>
            </div>
            <p className="insight-desc">{insight.description}</p>
            <div className="insight-rec">
              <strong>{t("insights.recommendation")}</strong> {insight.recommendation}
            </div>
          </motion.div>
        ))}
      </div>
    </div>
  );
}
