import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  Clock,
  RefreshCw,
  Wifi,
  WifiOff,
  UserPlus,
  AlertTriangle,
  Globe,
  Shield,
  ChevronDown,
} from "lucide-react";
import type { TimelineEvent } from "../types";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";
import { localizeTimelineDetail } from "../i18n/backendText";

function EventIcon({ type }: { type: string }) {
  switch (type) {
    case "device_online":
      return <Wifi size={16} className="event-icon event-online" />;
    case "device_offline":
      return <WifiOff size={16} className="event-icon event-offline" />;
    case "new_device":
      return <UserPlus size={16} className="event-icon event-new" />;
    case "latency_spike":
      return <AlertTriangle size={16} className="event-icon event-spike" />;
    case "internet_down":
      return <Globe size={16} className="event-icon event-down" />;
    case "internet_up":
      return <Globe size={16} className="event-icon event-up" />;
    default:
      return <Shield size={16} className="event-icon" />;
  }
}

function EventBadge({ type }: { type: string }) {
  const { t } = useTranslation();
  const labels: Record<string, string> = {
    device_online: t("timeline.online"),
    device_offline: t("timeline.offline"),
    new_device: t("timeline.newDevice"),
    latency_spike: t("timeline.latency"),
    internet_down: t("timeline.internetDown"),
    internet_up: t("timeline.internetUp"),
    auto_block: t("timeline.autoBlock"),
    daily_limit: t("timeline.dailyLimit"),
    auto_speed_test: t("timeline.autoSpeedTest"),
    automation_rule: t("timeline.automationRule"),
  };
  const cls = type.replace(/_/g, "-");
  return <span className={`event-badge event-badge-${cls}`}>{labels[type] || type}</span>;
}

function formatTime(ts: number, locale: string): string {
  const date = new Date(ts * 1000);
  return date.toLocaleString(locale);
}

export default function Timeline() {
  const { t, locale } = useTranslation();
  const [events, setEvents] = useState<TimelineEvent[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hasMore, setHasMore] = useState(true);
  const [filter, setFilter] = useState<string>("all");
  const offsetRef = useRef(0);
  const limit = 50;

  function timeAgo(ts: number): string {
    const now = Math.floor(Date.now() / 1000);
    const diff = now - ts;
    if (diff < 60) return t("presence.justNow");
    if (diff < 3600) return t("presence.minutesAgo", { m: Math.floor(diff / 60) });
    if (diff < 86400) return t("presence.hoursAgo", { h: Math.floor(diff / 3600) });
    return t("presence.daysAgo", { d: Math.floor(diff / 86400) });
  }

  const loadEvents = useCallback(
    async (reset: boolean = false) => {
      setLoading(true);
      setError(null);
      try {
        const currentOffset = reset ? 0 : offsetRef.current;
        const result = await invoke<TimelineEvent[]>("get_timeline", {
          limit,
          offset: currentOffset,
        });
        if (reset) {
          setEvents(result);
          offsetRef.current = limit;
        } else {
          setEvents((prev) => [...prev, ...result]);
          offsetRef.current += limit;
        }
        setHasMore(result.length === limit);
      } catch (e) {
        setError(String(e));
      } finally {
        setLoading(false);
      }
    },
    []
  );

  useEffect(() => {
    loadEvents(true);
  }, []);

  const filtered =
    filter === "all"
      ? events
      : events.filter((e) => e.event_type === filter);

  return (
    <PullToRefresh onRefresh={() => loadEvents(true)}>
    <div className="page">
      <div className="page-header">
        <h2>
          <Clock size={18} /> {t("timeline.title")}
        </h2>
        {!isAndroid && (
          <button
            className="btn btn-secondary"
            onClick={() => loadEvents(true)}
            disabled={loading}
          >
            <RefreshCw size={16} className={loading ? "spin" : ""} />
            {t("common.refresh")}
          </button>
        )}
      </div>

      {error && <div className="error-banner">{error}</div>}

      <div className="timeline-filters">
        {[
          "all",
          "new_device",
          "device_online",
          "device_offline",
          "latency_spike",
          "internet_down",
          "internet_up",
        ].map((f) => (
          <button
            key={f}
            className={`btn btn-sm ${filter === f ? "btn-primary" : "btn-ghost"}`}
            onClick={() => setFilter(f)}
          >
            {(() => {
              const filterLabels: Record<string, string> = {
                all: t("common.all"),
                new_device: t("timeline.newDevice"),
                device_online: t("timeline.deviceOnline"),
                device_offline: t("timeline.deviceOffline"),
                latency_spike: t("timeline.latencySpike"),
                internet_down: t("timeline.internetDown"),
                internet_up: t("timeline.internetUp"),
              };
              return filterLabels[f] || f;
            })()}
          </button>
        ))}
      </div>

      {filtered.length === 0 && !loading ? (
        <div className="empty-state">
          <Clock size={48} />
          <p>{t("timeline.noEvents")}</p>
          <p className="text-secondary">
            {t("timeline.noEventsHint")}
          </p>
        </div>
      ) : (
        <div className="timeline-list">
          {filtered.map((event, idx) => (
            <motion.div
              key={event.id}
              className="timeline-item"
              initial={{ opacity: 0, x: -12 }}
              animate={{ opacity: 1, x: 0 }}
              transition={{ delay: idx * 0.04 }}
            >
              <div className="timeline-icon">
                <EventIcon type={event.event_type} />
              </div>
              <div className="timeline-content">
                <div className="timeline-header">
                  <EventBadge type={event.event_type} />
                  {event.ip && (
                    <span className="timeline-ip">{event.ip}</span>
                  )}
                  <span className="timeline-time" title={formatTime(event.timestamp, locale)}>
                    {timeAgo(event.timestamp)}
                  </span>
                </div>
                {event.detail && (
                  <p className="timeline-detail">
                    {localizeTimelineDetail(event.event_type, event.detail, locale)}
                  </p>
                )}
              </div>
            </motion.div>
          ))}
        </div>
      )}

      {hasMore && !loading && events.length > 0 && (
        <div className="load-more">
          <button
            className="btn btn-secondary"
            onClick={() => loadEvents(false)}
          >
            <ChevronDown size={16} /> {t("timeline.loadMore")}
          </button>
        </div>
      )}

      {loading && events.length > 0 && (
        <div className="loading-inline">{t("timeline.loading")}</div>
      )}
    </div>
    </PullToRefresh>
  );
}
