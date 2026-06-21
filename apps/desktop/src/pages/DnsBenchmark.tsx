import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Globe, RefreshCw, Zap, Server, Timer } from "lucide-react";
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
  const [domain, setDomain] = useState("google.com");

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
          <button className="btn-primary" onClick={runBenchmark} disabled={loading}>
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
                  {report.results[0]?.avg_ms.toFixed(1)}ms
                </span>
                <span className="kpi-label">{t("dns.bestLatency")}</span>
              </div>
            </motion.div>
          </div>

          <div className="dns-results-table table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{t("table.number")}</th>
                  <th>Server</th>
                  <th>IP</th>
                  <th>{t("dns.avg")}</th>
                  <th>{t("dns.min")}</th>
                  <th>{t("dns.max")}</th>
                  <th>{t("dns.success")}</th>
                </tr>
              </thead>
              <tbody>
                {report.results.map((r, i) => (
                  <tr key={r.ip} className={i === 0 ? "dns-fastest" : ""}>
                    <td>{i + 1}</td>
                    <td>
                      <strong>{r.server}</strong>
                      {i === 0 && <span className="badge badge-success">{t("dns.fastest")}</span>}
                    </td>
                    <td className="mono">{r.ip}</td>
                    <td>{r.avg_ms.toFixed(1)}ms</td>
                    <td>{r.min_ms.toFixed(1)}ms</td>
                    <td>{r.max_ms.toFixed(1)}ms</td>
                    <td>{(r.success_rate * 100).toFixed(0)}%</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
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
