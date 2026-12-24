import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useParams, useNavigate } from "react-router-dom";
import { ArrowLeft, Clock, Loader, AlertCircle } from "lucide-react";
import type { PresenceEvent } from "../types";
import { useTranslation, type TranslationKey } from "../i18n";

function timeAgo(ts: number, t: (key: TranslationKey, params?: Record<string, string | number>) => string): string {
  const now = Math.floor(Date.now() / 1000);
  const diff = now - ts;
  if (diff < 60) return t("time.secondsAgo", { n: diff });
  if (diff < 3600) return t("time.minutesAgo", { n: Math.floor(diff / 60) });
  if (diff < 86400) return t("time.hoursAgo", { n: Math.floor(diff / 3600) });
  return t("time.daysAgo", { n: Math.floor(diff / 86400) });
}

export default function DeviceHistory() {
  const { ip } = useParams<{ ip: string }>();
  const navigate = useNavigate();
  const { t } = useTranslation();
  const [events, setEvents] = useState<PresenceEvent[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadHistory = useCallback(async () => {
    if (!ip) return;
    setLoading(true);
    try {
      const h = await invoke<PresenceEvent[]>("get_presence_history", { ip, limit: 100 });
      setEvents(h);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [ip]);

  useEffect(() => { loadHistory(); }, [loadHistory]);

  const { uptimePct, totalSessions } = useMemo(() => {
    const onlineEvents = events.filter((e) => e.event_type === "online");
    const offlineEvents = events.filter((e) => e.event_type === "offline");
    const sessions = Math.min(onlineEvents.length, offlineEvents.length);

    // Compute uptime for last 24h
    const now = Math.floor(Date.now() / 1000);
    const dayAgo = now - 86400;
    const recentEvents = events.filter((e) => e.timestamp >= dayAgo).sort((a, b) => a.timestamp - b.timestamp);
    let onlineSeconds = 0;
    let lastOnline: number | null = null;
    for (const evt of recentEvents) {
      if (evt.event_type === "online") {
        lastOnline = evt.timestamp;
      } else if (evt.event_type === "offline" && lastOnline !== null) {
        onlineSeconds += evt.timestamp - lastOnline;
        lastOnline = null;
      }
    }
    if (lastOnline !== null) {
      onlineSeconds += now - lastOnline;
    }
    return { uptimePct: ((onlineSeconds / 86400) * 100).toFixed(1), totalSessions: sessions };
  }, [events]);

  return (
    <div className="device-history-page">
      <header className="page-header">
        <button className="btn btn-back" onClick={() => navigate(`/devices/${ip}`)}>
          <ArrowLeft size={16} /> {t("common.back")}
        </button>
        <h2><Clock size={18} /> {t("deviceHistory.title")}</h2>
        <span className="mono" style={{ opacity: 0.6 }}>{ip}</span>
      </header>

      {error && (
        <div className="error-banner">
          <AlertCircle size={14} /><span>{error}</span>
        </div>
      )}

      {loading ? (
        <div className="loading"><Loader size={18} className="spin" /><span>{t("common.loading")}</span></div>
      ) : (
        <>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "1rem", marginBottom: "1.5rem" }}>
            <div className="detail-card" style={{ textAlign: "center" }}>
              <div style={{ fontSize: "2rem", fontWeight: 700, color: "var(--success)" }}>{uptimePct}%</div>
              <div style={{ fontSize: "0.75rem", opacity: 0.6 }}>{t("deviceHistory.uptime24h")}</div>
            </div>
            <div className="detail-card" style={{ textAlign: "center" }}>
              <div style={{ fontSize: "2rem", fontWeight: 700 }}>{totalSessions}</div>
              <div style={{ fontSize: "0.75rem", opacity: 0.6 }}>{t("deviceHistory.sessions")}</div>
            </div>
            <div className="detail-card" style={{ textAlign: "center" }}>
              <div style={{ fontSize: "2rem", fontWeight: 700 }}>{events.length}</div>
              <div style={{ fontSize: "0.75rem", opacity: 0.6 }}>{t("deviceHistory.totalEvents")}</div>
            </div>
          </div>

          {/* Uptime bar */}
          <div className="detail-card" style={{ marginBottom: "1rem" }}>
            <h3>{t("deviceHistory.uptimeBar")}</h3>
            <div style={{ display: "flex", height: 24, borderRadius: 8, overflow: "hidden", background: "rgba(255,255,255,0.05)" }}>
              <div style={{ width: `${uptimePct}%`, background: "var(--success)", transition: "width 0.5s" }} />
              <div style={{ flex: 1, background: "var(--error)", opacity: 0.3 }} />
            </div>
          </div>

          {/* Event list */}
          <div className="detail-card">
            <h3>{t("deviceHistory.events")}</h3>
            <div style={{ maxHeight: 400, overflowY: "auto" }}>
              {events.length === 0 ? (
                <p style={{ opacity: 0.5 }}>{t("deviceHistory.noEvents")}</p>
              ) : (
                events.map((evt, i) => (
                  <div
                    key={evt.id}
                    style={{
                      display: "flex", alignItems: "center", gap: 8, padding: "0.5rem 0",
                      borderBottom: i < events.length - 1 ? "1px solid rgba(255,255,255,0.05)" : "none",
                    }}
                  >
                    <span
                      style={{
                        width: 8, height: 8, borderRadius: "50%",
                        background: evt.event_type === "online" ? "var(--success)" : "var(--error)",
                      }}
                    />
                    <span style={{ fontWeight: 600, minWidth: 60, textTransform: "capitalize" }}>{evt.event_type}</span>
                    <span style={{ opacity: 0.5, fontSize: "0.8rem" }}>{timeAgo(evt.timestamp, t)}</span>
                    {evt.hostname && <span style={{ opacity: 0.4, fontSize: "0.75rem" }}>({evt.hostname})</span>}
                  </div>
                ))
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
