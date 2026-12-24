import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Activity, ArrowDown, ArrowUp, Loader, RefreshCw, Wifi } from "lucide-react";
import type { DeviceBandwidth, BandwidthHistoryEntry } from "../types";
import GlassCard from "../components/GlassCard";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";

function formatBytes(bytesPerSec: number): string {
  if (bytesPerSec < 1024) return `${bytesPerSec.toFixed(0)} B/s`;
  if (bytesPerSec < 1024 * 1024) return `${(bytesPerSec / 1024).toFixed(1)} KB/s`;
  return `${(bytesPerSec / (1024 * 1024)).toFixed(1)} MB/s`;
}

function formatMbps(mbps: number): string {
  if (mbps < 0.01) return "0 Mbps";
  if (mbps < 1) return `${(mbps * 1000).toFixed(0)} Kbps`;
  return `${mbps.toFixed(1)} Mbps`;
}

function MiniBarChart({ data, color, height = 40 }: { data: number[]; color: string; height?: number }) {
  if (data.length === 0) return null;
  const max = Math.max(...data, 1);
  return (
    <div style={{ display: "flex", alignItems: "flex-end", gap: 2, height }}>
      {data.slice(-30).map((v, i) => (
        <div
          key={i}
          style={{
            flex: 1,
            height: `${Math.max((v / max) * height, 1)}px`,
            background: color,
            borderRadius: 2,
            opacity: 0.7,
            minWidth: 3,
          }}
        />
      ))}
    </div>
  );
}

export default function Bandwidth() {
  const { t } = useTranslation();
  const [devices, setDevices] = useState<DeviceBandwidth[]>([]);
  const [selectedIp, setSelectedIp] = useState<string | null>(null);
  const [history, setHistory] = useState<BandwidthHistoryEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadDevices = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<DeviceBandwidth[]>("get_device_bandwidth");
      setDevices(result);
      // Auto-select first device if none selected
      if (!selectedIp && result.length > 0) {
        setSelectedIp(result[0].ip);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [selectedIp]);

  const loadHistory = useCallback(async (ip: string) => {
    try {
      const h = await invoke<BandwidthHistoryEntry[]>("get_bandwidth_history", { ip, limit: 100 });
      setHistory(h);
    } catch (e) {
      console.error("Failed to load bandwidth history:", e);
    }
  }, []);

  useEffect(() => { loadDevices(); }, []);
  useEffect(() => { if (selectedIp) loadHistory(selectedIp); }, [selectedIp, loadHistory]);

  const totalRx = devices.reduce((s, d) => s + d.rx_bytes_per_sec, 0);
  const totalTx = devices.reduce((s, d) => s + d.tx_bytes_per_sec, 0);

  const rxHistory = [...history].reverse().map((h) => h.rx_bytes_per_sec);
  const txHistory = [...history].reverse().map((h) => h.tx_bytes_per_sec);

  return (
    <PullToRefresh onRefresh={async () => { await loadDevices(); if (selectedIp) await loadHistory(selectedIp); }}>
    <div className="page">
      <header className="page-header">
        <h2><Activity size={18} /> {t("bandwidth.title")}</h2>
        {!isAndroid && (
          <button className="btn btn-secondary" onClick={loadDevices} disabled={loading}>
            {loading ? <Loader size={14} className="spin" /> : <RefreshCw size={14} />}
            {loading ? t("common.scanning") : t("common.refresh")}
          </button>
        )}
      </header>

      {error && <div className="error-banner">{error}</div>}

      <p className="text-secondary" style={{ margin: "-8px 0 16px", fontSize: "0.8rem" }}>
        {t("bandwidth.estimateHint")}
      </p>

      {/* Total bandwidth */}
      <div className="stats-grid" style={{ marginBottom: 16 }}>
        <GlassCard index={0}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <ArrowDown size={18} style={{ color: "var(--accent)" }} />
            <div>
              <div style={{ fontSize: "1.2rem", fontWeight: 700, color: "var(--accent)" }}>{formatMbps(totalRx * 8 / 1_000_000)}</div>
              <div style={{ fontSize: "0.7rem", opacity: 0.6 }}>{t("bandwidth.totalDownload")}</div>
            </div>
          </div>
        </GlassCard>
        <GlassCard index={1}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <ArrowUp size={18} style={{ color: "var(--success)" }} />
            <div>
              <div style={{ fontSize: "1.2rem", fontWeight: 700, color: "var(--success)" }}>{formatMbps(totalTx * 8 / 1_000_000)}</div>
              <div style={{ fontSize: "0.7rem", opacity: 0.6 }}>{t("bandwidth.totalUpload")}</div>
            </div>
          </div>
        </GlassCard>
        <GlassCard index={2}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Wifi size={18} />
            <div>
              <div style={{ fontSize: "1.2rem", fontWeight: 700 }}>{devices.length}</div>
              <div style={{ fontSize: "0.7rem", opacity: 0.6 }}>{t("bandwidth.activeDevices")}</div>
            </div>
          </div>
        </GlassCard>
      </div>

      {/* Per-device table */}
      {devices.length > 0 && (
        <GlassTable
          columns={[
            {
              key: "ip", header: "IP", priority: 1,
              render: (d) => (
                <button
                  className={`btn btn-sm ${selectedIp === d.ip ? "btn-primary" : "btn-secondary"}`}
                  style={{ padding: "2px 8px", fontSize: "0.8rem" }}
                  onClick={() => setSelectedIp(d.ip)}
                >
                  {d.ip}
                </button>
              ),
            },
            {
              key: "rx", header: t("table.download"), priority: 1,
              render: (d) => (
                <span style={{ color: "var(--accent)" }}>
                  <ArrowDown size={12} style={{ marginRight: 4 }} />
                  {formatMbps(d.rx_mbps)}
                </span>
              ),
            },
            {
              key: "tx", header: t("table.upload"), priority: 1,
              render: (d) => (
                <span style={{ color: "var(--success)" }}>
                  <ArrowUp size={12} style={{ marginRight: 4 }} />
                  {formatMbps(d.tx_mbps)}
                </span>
              ),
            },
          ] as Column<DeviceBandwidth>[]}
          data={devices.sort((a, b) => (b.rx_mbps + b.tx_mbps) - (a.rx_mbps + a.tx_mbps))}
          rowKey={(d) => d.ip}
        />
      )}

      {devices.length === 0 && !loading && (
        <div className="empty-state">
          <Activity size={40} />
          <p>{t("bandwidth.noData")}</p>
        </div>
      )}

      {/* Selected device history */}
      {selectedIp && history.length > 0 && (
        <motion.div
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          style={{ marginTop: 16 }}
        >
          <h3 style={{ marginBottom: 12 }}>
            {t("bandwidth.historyFor")} <span className="mono">{selectedIp}</span>
          </h3>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12, marginBottom: 16 }}>
            <GlassCard index={0}>
              <div style={{ fontSize: "0.7rem", opacity: 0.6, marginBottom: 4 }}>
                <ArrowDown size={12} style={{ color: "var(--accent)" }} /> {t("bandwidth.downloadHistory")}
              </div>
              <MiniBarChart data={rxHistory} color="var(--accent)" />
            </GlassCard>
            <GlassCard index={1}>
              <div style={{ fontSize: "0.7rem", opacity: 0.6, marginBottom: 4 }}>
                <ArrowUp size={12} style={{ color: "var(--success)" }} /> {t("bandwidth.uploadHistory")}
              </div>
              <MiniBarChart data={txHistory} color="var(--success)" />
            </GlassCard>
          </div>

          <GlassTable
            columns={[
              { key: "time", header: t("table.time"), priority: 1, render: (h) => new Date(h.timestamp * 1000).toLocaleString() },
              { key: "rx", header: t("table.download"), priority: 1, render: (h) => formatBytes(h.rx_bytes_per_sec) },
              { key: "tx", header: t("table.upload"), priority: 1, render: (h) => formatBytes(h.tx_bytes_per_sec) },
            ] as Column<BandwidthHistoryEntry>[]}
            data={history}
            rowKey={(h) => String(h.id)}
          />
        </motion.div>
      )}
    </div>
    </PullToRefresh>
  );
}
