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
import { useTranslation, type TranslationKey } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";

type InsightCopyKeys = {
  title: TranslationKey;
  desc: TranslationKey;
  rec: TranslationKey;
};

const INSIGHT_COPY_KEYS: Record<string, InsightCopyKeys> = {
  many_open_ports: { title: "insights.code.manyOpenPorts.title", desc: "insights.code.manyOpenPorts.desc", rec: "insights.code.manyOpenPorts.rec" },
  unidentified_devices: { title: "insights.code.unidentifiedDevices.title", desc: "insights.code.unidentifiedDevices.desc", rec: "insights.code.unidentifiedDevices.rec" },
  router_risky_services: { title: "insights.code.routerRiskyServices.title", desc: "insights.code.routerRiskyServices.desc", rec: "insights.code.routerRiskyServices.rec" },
  devices_without_hostname: { title: "insights.code.devicesWithoutHostname.title", desc: "insights.code.devicesWithoutHostname.desc", rec: "insights.code.devicesWithoutHostname.rec" },
  high_latency_devices: { title: "insights.code.highLatencyDevices.title", desc: "insights.code.highLatencyDevices.desc", rec: "insights.code.highLatencyDevices.rec" },
  high_network_load: { title: "insights.code.highNetworkLoad.title", desc: "insights.code.highNetworkLoad.desc", rec: "insights.code.highNetworkLoad.rec" },
  printers_detected: { title: "insights.code.printersDetected.title", desc: "insights.code.printersDetected.desc", rec: "insights.code.printersDetected.rec" },
  device_count_fluctuates: { title: "insights.code.deviceCountFluctuates.title", desc: "insights.code.deviceCountFluctuates.desc", rec: "insights.code.deviceCountFluctuates.rec" },
  unstable_device: { title: "insights.code.unstableDevice.title", desc: "insights.code.unstableDevice.desc", rec: "insights.code.unstableDevice.rec" },
  speed_degraded: { title: "insights.code.speedDegraded.title", desc: "insights.code.speedDegraded.desc", rec: "insights.code.speedDegraded.rec" },
  high_jitter: { title: "insights.code.highJitter.title", desc: "insights.code.highJitter.desc", rec: "insights.code.highJitter.rec" },
  many_unidentified: { title: "insights.code.manyUnidentified.title", desc: "insights.code.manyUnidentified.desc", rec: "insights.code.manyUnidentified.rec" },
};

const INSIGHT_CATEGORY_KEYS: Record<string, TranslationKey> = {
  Security: "insights.security",
  Performance: "insights.performance",
  Reliability: "insights.reliability",
  Optimization: "insights.optimization",
};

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
  const severityLabels: Record<string, string> = {
    Critical: t("insights.critical"),
    Warning: t("insights.warning"),
    Suggestion: t("insights.suggestion"),
    Info: t("insights.info"),
  };
  const cls = `severity-badge severity-${(severity || "info").toLowerCase()}`;
  const label = severityLabels[severity] || severity;
  return <span className={cls}>{label}</span>;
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

  const localizeInsight = (insight: Insight) => {
    const keys = insight.code ? INSIGHT_COPY_KEYS[insight.code] : undefined;
    if (!keys) {
      return {
        title: insight.title,
        description: insight.description,
        recommendation: insight.recommendation,
      };
    }
    const params = insight.params || {};
    return {
      title: t(keys.title, params),
      description: t(keys.desc, params),
      recommendation: t(keys.rec, params),
    };
  };

  const categoryLabel = (category: string): string =>
    INSIGHT_CATEGORY_KEYS[category] ? t(INSIGHT_CATEGORY_KEYS[category]) : category;

  const criticalCount = insights.filter((i) => i.severity === "Critical").length;
  const warningCount = insights.filter((i) => i.severity === "Warning").length;
  const suggestionCount = insights.filter((i) => i.severity === "Suggestion").length;

  return (
    <PullToRefresh onRefresh={loadInsights}>
    <div className="page">
      <div className="page-header">
        <h2>
          <Lightbulb size={18} /> {t("insights.title")}
        </h2>
        {!isAndroid && (
          <button className="btn btn-secondary" onClick={loadInsights} disabled={loading}>
            <RefreshCw size={16} className={loading ? "spin" : ""} />
            {t("common.refresh")}
          </button>
        )}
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
        {filtered.map((insight, i) => {
          const copy = localizeInsight(insight);
          return (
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
                  {copy.title}
                </div>
                <div className="insight-badges">
                  <SeverityBadge severity={insight.severity} />
                  <span className="badge">{categoryLabel(insight.category)}</span>
                </div>
              </div>
              <p className="insight-desc">{copy.description}</p>
              <div className="insight-rec">
                <strong>{t("insights.recommendation")}</strong> {copy.recommendation}
              </div>
            </motion.div>
          );
        })}
      </div>
    </div>
    </PullToRefresh>
  );
}
