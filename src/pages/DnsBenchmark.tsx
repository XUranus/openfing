import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Globe, RefreshCw, Zap, Server, Timer } from "lucide-react";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";

interface DnsBenchmarkResult {
  server: string;
  ip: string;
  avg_ms: number;
  min_ms: number;
  max_ms: number;
  success_rate: number;
}

interface DnsBenchmarkReport {
  results: DnsBenchmarkResult[];
  fastest: string;
  query_domain: string;
}

export default function DnsBenchmark() {
  const { t } = useTranslation();
  const [report, setReport] = useState<DnsBenchmarkReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [domain, setDomain] = useState("baidu.com");

  const runBenchmark = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<DnsBenchmarkReport>("dns_benchmark", { domain });
      setReport(result);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [domain]);

  return (
    <div className="page">
      <div className="page-header">
        <h2>
          <Globe size={18} /> {t("dns.title")}
        </h2>
        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <input
            type="text"
            value={domain}
            onChange={(e) => setDomain(e.target.value)}
            placeholder={t("dns.domainPlaceholder")}
            className="dns-domain-input"
          />
          <button className="btn btn-primary" onClick={runBenchmark} disabled={loading}>
            {loading ? <RefreshCw size={16} className="spin" /> : <Zap size={16} />}
            {loading ? t("dns.testing") : t("dns.runBenchmark")}
          </button>
        </div>
      </div>

      {error && (
        <div className="error-banner">
          <span>{error}</span>
        </div>
      )}

      {report && (
        <>
          <div className="stats-grid">
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0 }}
            >
              <div className="kpi-icon"><Server size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{report.results.length}</span>
                <span className="kpi-label">{t("dns.serversTested")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.06 }}
            >
              <div className="kpi-icon"><Zap size={16} style={{ color: "var(--success)" }} /></div>
              <div className="kpi-body">
                <span className="kpi-value" style={{ color: "var(--success)" }}>
                  {report.fastest}
                </span>
                <span className="kpi-label">{t("dns.fastestServer")}</span>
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
                <span className="kpi-value">
                  {report.results[0] && report.results[0].success_rate > 0
                    ? `${report.results[0].avg_ms.toFixed(1)}ms`
                    : "—"}
                </span>
                <span className="kpi-label">{t("dns.bestLatency")}</span>
              </div>
            </motion.div>
          </div>

          <GlassTable
            className="dns-results-table"
            columns={[
              { key: "num", header: t("table.number"), width: 50, priority: 1, render: (_, i) => i + 1 },
              {
                key: "server", header: "Server", priority: 1,
                render: (r, i) => (
                  <>
                    <strong>{r.server}</strong>
                    {i === 0 && <span className="badge badge-success">{t("dns.fastest")}</span>}
                  </>
                ),
              },
              { key: "ip", header: "IP", priority: 2, render: (r) => <span className="mono">{r.ip}</span> },
              { key: "avg", header: t("dns.avg"), priority: 1, render: (r) => r.success_rate > 0 ? `${r.avg_ms.toFixed(1)}ms` : "—" },
              { key: "min", header: t("dns.min"), priority: 3, render: (r) => r.success_rate > 0 ? `${r.min_ms.toFixed(1)}ms` : "—" },
              { key: "max", header: t("dns.max"), priority: 3, render: (r) => r.success_rate > 0 ? `${r.max_ms.toFixed(1)}ms` : "—" },
              { key: "success", header: t("dns.success"), priority: 2, render: (r) => `${(r.success_rate * 100).toFixed(0)}%` },
            ] as Column<DnsBenchmarkResult>[]}
            data={report.results}
            rowKey={(r) => r.ip}
          />
        </>
      )}

      {!report && !loading && !error && (
        <div className="empty-state">
          <Globe size={48} />
          <h3>{t("dns.title")}</h3>
          <p>{t("dns.emptyHint")}</p>
        </div>
      )}
    </div>
  );
}
