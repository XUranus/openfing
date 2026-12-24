import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Users, RefreshCw, Clock } from "lucide-react";
import type { PresenceStatus, PresenceEvent } from "../types";
import SegmentedControl from "../components/SegmentedControl";
import StatusPulse from "../components/StatusPulse";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";

function formatTime(ts: number): string {
  return new Date(ts * 1000).toLocaleString();
}

export default function Presence() {
  const { t } = useTranslation();
  const [devices, setDevices] = useState<PresenceStatus[]>([]);
  const [history, setHistory] = useState<PresenceEvent[]>([]);
  const [selectedIp, setSelectedIp] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<"home" | "away">("home");

  function timeAgo(ts: number): string {
    const now = Math.floor(Date.now() / 1000);
    const diff = now - ts;
    if (diff < 60) return t("presence.justNow");
    if (diff < 3600) return t("presence.minutesAgo", { m: Math.floor(diff / 60) });
    if (diff < 86400) return t("presence.hoursAgo", { h: Math.floor(diff / 3600) });
    return t("presence.daysAgo", { d: Math.floor(diff / 86400) });
  }

  function durationSince(ts: number): string {
    const now = Math.floor(Date.now() / 1000);
    const diff = now - ts;
    const hours = Math.floor(diff / 3600);
    const mins = Math.floor((diff % 3600) / 60);
    if (hours > 24) return `${Math.floor(hours / 24)}d ${hours % 24}h`;
    if (hours > 0) return `${hours}h ${mins}m`;
    return `${mins}m`;
  }

  const loadPresence = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<PresenceStatus[]>("get_all_presence");
      setDevices(result);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  const loadHistory = useCallback(async (ip: string) => {
    try {
      const result = await invoke<PresenceEvent[]>("get_presence_history", {
        ip,
        limit: 30,
      });
      setHistory(result);
      setSelectedIp(ip);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    loadPresence();
  }, [loadPresence]);

  const onlineDevices = devices.filter((d) => d.is_online);
  const offlineDevices = devices.filter((d) => !d.is_online);
  const visibleDevices = tab === "home" ? onlineDevices : offlineDevices;

  return (
    <PullToRefresh onRefresh={loadPresence}>
    <div className="page">
      <div className="page-header">
        <h2>
          <Users size={20} /> {t("presence.title")}
        </h2>
        {!isAndroid && (
          <button
            className="btn btn-secondary"
            onClick={loadPresence}
            disabled={loading}
          >
            <RefreshCw size={14} className={loading ? "spin" : ""} />
            {t("common.refresh")}
          </button>
        )}
      </div>

      {error && <div className="error-banner">{error}</div>}

      <div className="stats-grid">
        <div className="kpi-card">
          <div className="kpi-icon online">
            <Users size={18} />
          </div>
          <div className="kpi-body">
            <div className="kpi-value" style={{ color: "var(--success)" }}>{onlineDevices.length}</div>
            <div className="kpi-label">{t("presence.home")}</div>
          </div>
        </div>
        <div className="kpi-card">
          <div className="kpi-icon">
            <Users size={18} />
          </div>
          <div className="kpi-body">
            <div className="kpi-value">{offlineDevices.length}</div>
            <div className="kpi-label">{t("presence.away")}</div>
          </div>
        </div>
        <div className="kpi-card">
          <div className="kpi-icon">
            <Users size={18} />
          </div>
          <div className="kpi-body">
            <div className="kpi-value">{devices.length}</div>
            <div className="kpi-label">{t("presence.totalTracked")}</div>
          </div>
        </div>
      </div>

      <div style={{ marginBottom: 16, maxWidth: 240 }}>
        <SegmentedControl
          options={[
            { label: t("presence.homeCount", { count: onlineDevices.length }), value: "home" },
            { label: t("presence.awayCount", { count: offlineDevices.length }), value: "away" },
          ]}
          value={tab}
          onChange={(v) => setTab(v as "home" | "away")}
        />
      </div>

      <div className="presence-layout">
        <div className="presence-list">
          <div key={tab}>
            {visibleDevices.length === 0 ? (
              <p style={{ padding: "20px 0", textAlign: "center", color: "var(--text-secondary)" }}>
                {tab === "home" ? t("presence.noOnline") : t("presence.noOffline")}
              </p>
            ) : (
              visibleDevices.map((d, i) => (
                <motion.div
                  key={d.ip}
                  className={`presence-card ${selectedIp === d.ip ? "selected" : ""}`}
                  onClick={() => loadHistory(d.ip)}
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ delay: i * 0.04, duration: 0.2 }}
                  style={{ marginBottom: 6 }}
                >
                  <StatusPulse online={d.is_online} />
                  <div className="presence-info">
                    <div className="presence-name">
                      {d.hostname || d.vendor || d.ip}
                    </div>
                    <div className="presence-meta">
                      {d.ip}
                      {d.vendor && ` · ${d.vendor}`}
                    </div>
                  </div>
                  {d.since && (
                    <div className="presence-duration">
                      {tab === "home" ? t("presence.forDuration", { duration: durationSince(d.since) }) : t("presence.sinceTime", { time: timeAgo(d.since) })}
                    </div>
                  )}
                </motion.div>
              ))
            )}
          </div>
        </div>

        <div className="presence-history">
          <h3>
            <Clock size={16} /> {t("presence.activityHistory")}
            {selectedIp && <span style={{ color: "var(--text-secondary)", fontWeight: 400 }}> — {selectedIp}</span>}
          </h3>
          {!selectedIp ? (
            <div className="empty-state-small">
              <p>{t("presence.selectDevice")}</p>
            </div>
          ) : history.length === 0 ? (
            <div className="empty-state-small">
              <p>{t("presence.noHistory")}</p>
            </div>
          ) : (
            <div className="presence-timeline">
              {history.map((evt, i) => (
                <motion.div
                  key={evt.id}
                  className="presence-event"
                  initial={{ opacity: 0, x: -8 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{ delay: i * 0.03, duration: 0.2 }}
                >
                  <div
                    className={`presence-event-dot ${evt.event_type === "online" ? "online" : "offline"}`}
                  />
                  <div className="presence-event-info">
                    <span className="presence-event-type">
                      {evt.event_type === "online" ? t("presence.arrived") : t("presence.left")}
                    </span>
                    <span className="presence-event-time">
                      {formatTime(evt.timestamp)}
                    </span>
                  </div>
                </motion.div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
    </PullToRefresh>
  );
}
