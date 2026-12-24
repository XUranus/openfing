import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Globe, Activity, ArrowDown, ArrowUp, Clock, History, Download, Upload, Wifi } from "lucide-react";
import type { IspRecord } from "../types";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";

export default function IspBenchmark() {
  const { t } = useTranslation();
  const [result, setResult] = useState<IspRecord | null>(null);
  const [history, setHistory] = useState<IspRecord[]>([]);
  const [testing, setTesting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadHistory = useCallback(async (setResultFromHistory: boolean = false) => {
    try {
      const h = await invoke<IspRecord[]>("get_isp_history", { limit: 20 });
      setHistory(h);
      if (setResultFromHistory && h.length > 0) {
        setResult(h[0]);
      }
    } catch (e) {
      console.error("Failed to load ISP history:", e);
    }
  }, []);

  useEffect(() => {
    loadHistory(true);
  }, [loadHistory]);

  async function runBenchmark() {
    setTesting(true);
    setError(null);
    try {
      const r = await invoke<IspRecord>("run_isp_benchmark");
      setResult(r);
      await loadHistory(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setTesting(false);
    }
  }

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
    <div className="page">
      <div className="page-header">
        <h2>
          <Globe size={18} /> {t("isp.title")}
        </h2>
      </div>

      <p className="text-secondary" style={{ marginBottom: 16 }}>
        {t("isp.description")}
      </p>

      <div className="speed-hero">
        <button
          className={`btn btn-speed ${testing ? "testing" : ""}`}
          onClick={runBenchmark}
          disabled={testing}
        >
          {testing ? (
            <>
              <Activity className="spin" size={32} />
              {t("isp.testing")}
            </>
          ) : (
            <>
              <Globe size={32} />
              {t("isp.runBenchmark")}
            </>
          )}
        </button>
      </div>

      {error && <div className="error-banner">{error}</div>}

      {result && (
        <div className="speed-results isp-results">
          <div className="speed-card main">
            <ArrowDown size={18} className="download-icon" />
            <div className="speed-value">{result.download_mbps.toFixed(1)}</div>
            <div className="speed-unit">{t("isp.mbpsDownload")}</div>
          </div>
          <div className="speed-card main">
            <ArrowUp size={18} className="upload-icon" />
            <div className="speed-value">{result.upload_mbps.toFixed(1)}</div>
            <div className="speed-unit">{t("isp.mbpsUpload")}</div>
          </div>
          <div className="speed-card">
            <Clock size={16} />
            <div className="speed-value">{result.ping_ms.toFixed(1)}</div>
            <div className="speed-unit">{t("isp.msPing")}</div>
          </div>
          <div className="speed-card">
            <Activity size={16} />
            <div className="speed-value">{result.jitter_ms.toFixed(1)}</div>
            <div className="speed-unit">{t("isp.msJitter")}</div>
          </div>
          {result.isp_name && (
            <div className="speed-server">
              {t("isp.ispName", { name: result.isp_name })}
            </div>
          )}
          {result.public_ip && (
            <div className="speed-server">
              {t("isp.publicIp", { ip: result.public_ip })}
            </div>
          )}
          {result.server && (
            <div className="speed-server">
              {t("isp.server", { server: result.server })}
            </div>
          )}
        </div>
      )}

      {history.length > 0 && (
        <div className="speed-history">
          <h3>
            <History size={16} /> {t("isp.history")}
          </h3>
          <div className="stats-grid">
            <div className="kpi-card">
              <div className="kpi-icon"><Download size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{avgDownload}</div>
                <div className="kpi-label">{t("isp.avgDownload")}</div>
              </div>
            </div>
            <div className="kpi-card">
              <div className="kpi-icon"><Upload size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{avgUpload}</div>
                <div className="kpi-label">{t("isp.avgUpload")}</div>
              </div>
            </div>
            <div className="kpi-card">
              <div className="kpi-icon online"><Wifi size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{bestPing}</div>
                <div className="kpi-label">{t("isp.bestPing")}</div>
              </div>
            </div>
            <div className="kpi-card">
              <div className="kpi-icon"><Activity size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{history.length}</div>
                <div className="kpi-label">{t("isp.testsRun")}</div>
              </div>
            </div>
          </div>

          <GlassTable
            columns={[
              { key: "date", header: t("table.date"), priority: 1, render: (h) => new Date(h.timestamp * 1000).toLocaleString() },
              { key: "download", header: t("table.download"), priority: 1, render: (h) => `${h.download_mbps.toFixed(1)} Mbps` },
              { key: "upload", header: t("table.upload"), priority: 1, render: (h) => `${h.upload_mbps.toFixed(1)} Mbps` },
              { key: "ping", header: t("table.ping"), priority: 2, render: (h) => `${h.ping_ms.toFixed(1)} ms` },
              { key: "isp", header: t("isp.isp"), priority: 2, render: (h) => h.isp_name || "—" },
              { key: "ip", header: t("isp.publicIpHeader"), priority: 3, render: (h) => <span className="mono">{h.public_ip || "—"}</span> },
            ] as Column<IspRecord>[]}
            data={history}
            rowKey={(h) => String(h.id)}
          />
        </div>
      )}
    </div>
  );
}
