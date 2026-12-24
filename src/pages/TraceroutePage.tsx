import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Route, RefreshCw, Play, Hash, Target, Timer } from "lucide-react";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";
import { isAndroid } from "../utils/platform";

interface TracerouteHop {
  hop: number;
  ip: string | null;
  rtt_ms: number | null;
  hostname: string | null;
}

interface TracerouteResult {
  target: string;
  hops: TracerouteHop[];
  total_ms: number;
}

export default function TraceroutePage() {
  const { t } = useTranslation();
  const [target, setTarget] = useState("");
  const [result, setResult] = useState<TracerouteResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const runTrace = useCallback(async () => {
    if (!target.trim()) return;
    setLoading(true);
    setError(null);
    setResult(null);
    try {
      const r = await invoke<TracerouteResult>("traceroute", { target: target.trim() });
      setResult(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [target]);

  return (
    <div className="page">
      <div className="page-header">
        <h2>
          <Route size={18} /> {t("traceroute.title")}
        </h2>
        <div className={`traceroute-controls ${isAndroid ? "traceroute-controls-android" : ""}`}>
          <input
            type="text"
            value={target}
            onChange={(e) => setTarget(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && runTrace()}
            placeholder={t("traceroute.placeholder")}
            className="dns-domain-input"
          />
          <button className="btn btn-primary" onClick={runTrace} disabled={loading || !target.trim()}>
            {loading ? <RefreshCw size={16} className="spin" /> : <Play size={16} />}
            {loading ? t("traceroute.tracing") : t("traceroute.trace")}
          </button>
        </div>
      </div>

      {error && (
        <div className="error-banner">
          <span>{error}</span>
        </div>
      )}

      {result && (
        <>
          <div className="stats-grid">
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0 }}
            >
              <div className="kpi-icon"><Hash size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{result.hops.length}</span>
                <span className="kpi-label">{t("traceroute.hops")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.06 }}
            >
              <div className="kpi-icon"><Target size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{result.target}</span>
                <span className="kpi-label">{t("traceroute.target")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.12 }}
            >
              <div className="kpi-icon"><Timer size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{(result.total_ms / 1000).toFixed(1)}s</span>
                <span className="kpi-label">{t("traceroute.totalTime")}</span>
              </div>
            </motion.div>
          </div>

          <GlassTable
            className="traceroute-table"
            columns={[
              { key: "hop", header: t("traceroute.hop"), width: 60, priority: 1, render: (h) => <span className="mono">{h.hop}</span> },
              { key: "ip", header: "IP", priority: 1, render: (h) => <span className="mono">{h.ip || "*"}</span> },
              { key: "hostname", header: t("table.hostname"), priority: 2, render: (h) => h.hostname || "-" },
              { key: "rtt", header: t("traceroute.rtt"), priority: 1, render: (h) => h.rtt_ms !== null ? `${h.rtt_ms.toFixed(1)}ms` : "*" },
            ] as Column<TracerouteHop>[]}
            data={result.hops}
            rowKey={(h) => String(h.hop)}
          />
        </>
      )}

      {!result && !loading && !error && (
        <div className="empty-state">
          <Route size={48} />
          <h3>{t("traceroute.title")}</h3>
          <p>{t("traceroute.emptyHint")}</p>
        </div>
      )}
    </div>
  );
}
