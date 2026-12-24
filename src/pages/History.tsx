import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { History as HistoryIcon, RefreshCw, Monitor, Timer, Hash } from "lucide-react";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";

interface ScanHistoryEntry {
  id: number;
  timestamp: number;
  device_count: number;
  duration_ms: number;
}

function formatTime(ts: number): string {
  const d = new Date(ts * 1000);
  return d.toLocaleString();
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

export default function ScanHistory() {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<ScanHistoryEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const loadHistory = useCallback(async () => {
    setLoading(true);
    try {
      const result = await invoke<ScanHistoryEntry[]>("get_scan_history", { limit: 100 });
      setEntries(result);
    } catch (e) {
      console.error("Failed to load scan history:", e);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadHistory();
  }, [loadHistory]);

  const maxDevices = Math.max(...entries.map((e) => e.device_count), 1);

  return (
    <PullToRefresh onRefresh={loadHistory}>
    <div className="page">
      <div className="page-header">
        <h2>
          <HistoryIcon size={18} /> {t("history.title")}
        </h2>
        {!isAndroid && (
          <button className="btn btn-secondary" onClick={loadHistory} disabled={loading}>
            <RefreshCw size={16} className={loading ? "spin" : ""} />
          </button>
        )}
      </div>

      {entries.length === 0 && !loading && (
        <div className="empty-state">
          <HistoryIcon size={48} />
          <h3>{t("history.noHistory")}</h3>
          <p>{t("history.noHistoryHint")}</p>
        </div>
      )}

      {entries.length > 0 && (
        <>
          <div className="stats-grid">
            <div className="kpi-card">
              <div className="kpi-icon"><Hash size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{entries.length}</div>
                <div className="kpi-label">{t("history.totalScans")}</div>
              </div>
            </div>
            <div className="kpi-card">
              <div className="kpi-icon online"><Monitor size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{entries.length > 0 ? entries[0].device_count : 0}</div>
                <div className="kpi-label">{t("history.lastScanDevices")}</div>
              </div>
            </div>
            <div className="kpi-card">
              <div className="kpi-icon"><Timer size={16} /></div>
              <div className="kpi-body">
                <div className="kpi-value">{entries.length > 0 ? formatDuration(entries[0].duration_ms) : "-"}</div>
                <div className="kpi-label">{t("history.lastScanDuration")}</div>
              </div>
            </div>
          </div>

          {/* Simple bar chart */}
          <div className="history-chart">
            <h3>{t("history.devicesOverTime")}</h3>
            <div className="chart-container">
              {entries
                .slice()
                .reverse()
                .slice(-30)
                .map((entry, i) => (
                  <motion.div
                    key={entry.id}
                    className="chart-bar-wrapper"
                    title={t("history.devicesAtTime", { count: entry.device_count, time: formatTime(entry.timestamp) })}
                    initial={{ scaleY: 0 }}
                    animate={{ scaleY: 1 }}
                    transition={{ delay: i * 0.02, duration: 0.3 }}
                    style={{ originY: 1 }}
                  >
                    <div
                      className="chart-bar"
                      style={{ height: `${(entry.device_count / maxDevices) * 100}%` }}
                    />
                    <span className="chart-label">{entry.device_count}</span>
                  </motion.div>
                ))}
            </div>
          </div>

          {/* History table */}
          <GlassTable
            className="history-table"
            columns={[
              { key: "id", header: t("table.number"), width: 60, priority: 1, render: (e) => <span className="mono">{e.id}</span> },
              { key: "time", header: t("table.time"), priority: 1, render: (e) => formatTime(e.timestamp) },
              { key: "devices", header: t("table.devices"), priority: 1, render: (e) => e.device_count },
              { key: "duration", header: t("table.duration"), priority: 2, render: (e) => formatDuration(e.duration_ms) },
            ] as Column<ScanHistoryEntry>[]}
            data={entries}
            rowKey={(e) => String(e.id)}
          />
        </>
      )}
    </div>
    </PullToRefresh>
  );
}
