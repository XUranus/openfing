import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Wifi, Loader, AlertCircle, Radio, Signal, CheckCircle, BarChart3 } from "lucide-react";
import type { WifiAnalysis as WifiAnalysisType, ChannelInfo, WifiNetwork } from "../types";
import GlassCard from "../components/GlassCard";
import { useTranslation } from "../i18n";

function signalBars(dbm: number): number {
  if (dbm >= -50) return 4;
  if (dbm >= -60) return 3;
  if (dbm >= -70) return 2;
  return 1;
}

function signalColor(dbm: number): string {
  if (dbm >= -50) return "var(--success)";
  if (dbm >= -60) return "#4ade80";
  if (dbm >= -70) return "var(--warning)";
  return "var(--danger)";
}

type SignalLabelKey = "wifi.excellent" | "wifi.good" | "wifi.fair" | "wifi.weak";

function signalLabel(dbm: number, t: (key: SignalLabelKey) => string): string {
  if (dbm >= -50) return t("wifi.excellent");
  if (dbm >= -60) return t("wifi.good");
  if (dbm >= -70) return t("wifi.fair");
  return t("wifi.weak");
}

function SignalStrength({ dbm }: { dbm: number }) {
  const { t } = useTranslation();
  const bars = signalBars(dbm);
  return (
    <div className="signal-bars" title={`${dbm} dBm — ${signalLabel(dbm, t)}`}>
      {[1, 2, 3, 4].map((i) => (
        <div
          key={i}
          className="signal-bar"
          style={{
            height: `${i * 4 + 4}px`,
            background: i <= bars ? signalColor(dbm) : "rgba(255,255,255,0.15)",
          }}
        />
      ))}
      <span style={{ marginLeft: 4, fontSize: "0.75rem", opacity: 0.7 }}>{dbm}</span>
    </div>
  );
}

const GAUGE_PADDING = 6;
const GAUGE_STROKE = 5;

function SignalGauge({ dbm, size = 60 }: { dbm: number; size?: number }) {
  const { t } = useTranslation();
  const pct = Math.min(100, Math.max(0, ((dbm + 100) / 70) * 100));
  const color = signalColor(dbm);
  const r = size / 2 - GAUGE_PADDING;
  const circumference = Math.PI * r; // half circle
  const offset = circumference * (1 - pct / 100);
  const cy = size / 2 + GAUGE_PADDING;
  const svgHeight = cy + GAUGE_PADDING;

  return (
    <div className="signal-gauge" title={`${dbm} dBm — ${signalLabel(dbm, t)}`}>
      <svg width={size} height={svgHeight} viewBox={`0 0 ${size} ${svgHeight}`}>
        <path
          d={`M ${GAUGE_PADDING} ${cy} A ${r} ${r} 0 0 1 ${size - GAUGE_PADDING} ${cy}`}
          fill="none"
          stroke="rgba(128,128,128,0.2)"
          strokeWidth={GAUGE_STROKE}
          strokeLinecap="round"
        />
        <path
          d={`M ${GAUGE_PADDING} ${cy} A ${r} ${r} 0 0 1 ${size - GAUGE_PADDING} ${cy}`}
          fill="none"
          stroke={color}
          strokeWidth={GAUGE_STROKE}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
        />
      </svg>
      {/* Value sits outside the arc so the progress stroke never covers it */}
      <span className="signal-gauge-value" style={{ color }}>{dbm}</span>
      {size >= 50 && <span className="signal-gauge-label">{signalLabel(dbm, t)}</span>}
    </div>
  );
}

/** Pre-compute vendor map from BSSIDs using backend OUI lookup (cached). */
function useVendorMap(networks: WifiNetwork[]): Map<string, string> {
  const [vendors, setVendors] = useState<Map<string, string>>(new Map());
  const cacheRef = useRef<Map<string, string>>(new Map());

  useEffect(() => {
    if (networks.length === 0) return;
    const uncached = networks.filter((n) => !cacheRef.current.has(n.bssid));
    if (uncached.length === 0) {
      setVendors(new Map(cacheRef.current));
      return;
    }

    Promise.all(
      uncached.map((n) =>
        invoke<string | null>("lookup_mac_vendor", { mac: n.bssid })
          .then((v) => ({ bssid: n.bssid, vendor: v || "" }))
          .catch(() => ({ bssid: n.bssid, vendor: "" }))
      )
    ).then((results) => {
      for (const { bssid, vendor } of results) {
        cacheRef.current.set(bssid, vendor);
      }
      setVendors(new Map(cacheRef.current));
    });
  }, [networks]);

  return vendors;
}

const OVERLAP_CHANNELS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];

function ChannelOverlapChart({ networks }: { networks: WifiNetwork[] }) {
  const { t } = useTranslation();
  const nets24 = networks.filter((n) => n.frequency_mhz >= 2400 && n.frequency_mhz < 2500);
  if (nets24.length === 0) return null;

  // Pre-compute overlap counts for each channel (B3 fix)
  const overlapCounts: Map<number, number> = new Map();
  for (const ch of OVERLAP_CHANNELS) {
    overlapCounts.set(ch, nets24.filter((n) => Math.abs((n.channel as number) - ch) <= 4).length);
  }
  const maxOverlap = Math.max(...overlapCounts.values(), 1);

  return (
    <div style={{ marginTop: 12 }}>
      <h4 style={{ fontSize: "0.8rem", opacity: 0.7, marginBottom: 8 }}>{t("wifi.channelOverlap")}</h4>
      <div style={{ display: "flex", alignItems: "flex-end", gap: 4, height: 60 }}>
        {OVERLAP_CHANNELS.map((ch) => {
          const count = overlapCounts.get(ch) || 0;
          const h = (count / maxOverlap) * 50;
          return (
            <div key={ch} style={{ flex: 1, display: "flex", flexDirection: "column", alignItems: "center", gap: 2 }}>
              <div
                style={{
                  width: "100%",
                  height: `${Math.max(h, 4)}px`,
                  background: count > 3 ? "var(--danger)" : count > 1 ? "var(--warning)" : "var(--success)",
                  borderRadius: 3,
                  opacity: 0.8,
                  transition: "height 0.3s",
                }}
                title={t("wifi.apCount", { count })}
              />
              <span style={{ fontSize: "0.55rem", opacity: 0.6 }}>{ch}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

export default function WifiAnalysis() {
  const { t } = useTranslation();
  const [data, setData] = useState<WifiAnalysisType | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const vendors = useVendorMap(data?.networks || []);

  const runScan = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<WifiAnalysisType>("get_wifi_channels");
      setData(result);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { runScan(); }, [runScan]);

  const channels24 = data?.channels.filter((c) => c.band === "2.4GHz") || [];
  const channels5 = data?.channels.filter((c) => c.band === "5GHz") || [];

  const signalDistribution = data ? {
    excellent: data.networks.filter((n) => n.signal_dbm >= -50).length,
    good: data.networks.filter((n) => n.signal_dbm >= -60 && n.signal_dbm < -50).length,
    fair: data.networks.filter((n) => n.signal_dbm >= -70 && n.signal_dbm < -60).length,
    weak: data.networks.filter((n) => n.signal_dbm < -70).length,
  } : null;

  function renderChannelBar(channels: ChannelInfo[], recommended: number) {
    const maxAp = Math.max(...channels.map((c) => c.ap_count), 1);
    return (
      <div className="channel-chart">
        {channels.map((ch) => (
          <div key={ch.channel} className="channel-bar-group" style={{ flex: 1 }}>
            <div className="channel-bar-wrap">
              <div
                className="channel-bar"
                style={{
                  height: `${(ch.ap_count / maxAp) * 80}px`,
                  background: ch.channel === recommended ? "var(--success)" : "var(--accent)",
                  opacity: ch.channel === recommended ? 1 : 0.7,
                }}
              />
            </div>
            <span className="channel-label" style={{ fontSize: "0.65rem", opacity: 0.7 }}>
              {ch.channel}
              {ch.channel === recommended && <CheckCircle size={10} style={{ marginLeft: 2 }} />}
            </span>
            <span style={{ fontSize: "0.6rem", opacity: 0.5 }}>{t("wifi.apCount", { count: ch.ap_count })}</span>
          </div>
        ))}
      </div>
    );
  }

  return (
    <div className="wifi-page">
      <header className="page-header">
        <h2><Wifi size={18} /> {t("wifi.title")}</h2>
        <button className="btn btn-primary" onClick={runScan} disabled={loading}>
          {loading ? <Loader size={14} className="spin" /> : <Radio size={14} />}
          {loading ? t("wifi.scanning") : t("wifi.scan")}
        </button>
      </header>

      {error && (
        <div className="error-banner">
          <AlertCircle size={14} /><span>{error}</span>
        </div>
      )}

      {data?.connected_ssid && (
        <div className="connected-info" style={{ display: "flex", alignItems: "center", gap: 12, padding: "0.75rem 1rem", background: "rgba(255,255,255,0.05)", borderRadius: 12, marginBottom: "1rem" }}>
          <Signal size={18} />
          <div>
            <strong>{data.connected_ssid}</strong>
            <span style={{ marginLeft: 8, opacity: 0.6 }}>Ch {data.connected_channel}</span>
          </div>
          {data.connected_signal !== null && <SignalStrength dbm={data.connected_signal} />}
        </div>
      )}

      {data && (
        <>
          {/* Signal Strength Distribution */}
          {signalDistribution && (
            <GlassCard index={0}>
              <h3 style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 12 }}>
                <BarChart3 size={16} /> {t("wifi.signalDistribution")}
              </h3>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 8 }}>
                {[
                  { label: t("wifi.excellent"), count: signalDistribution.excellent, color: "var(--success)", range: "≥ -50 dBm" },
                  { label: t("wifi.good"), count: signalDistribution.good, color: "#4ade80", range: "-60 ~ -50 dBm" },
                  { label: t("wifi.fair"), count: signalDistribution.fair, color: "var(--warning)", range: "-70 ~ -60 dBm" },
                  { label: t("wifi.weak"), count: signalDistribution.weak, color: "var(--danger)", range: "< -70 dBm" },
                ].map((s) => (
                  <div key={s.label} style={{ textAlign: "center", padding: "8px 4px", borderRadius: 8, background: "rgba(255,255,255,0.03)" }}>
                    <div style={{ fontSize: "1.5rem", fontWeight: 700, color: s.color }}>{s.count}</div>
                    <div style={{ fontSize: "0.7rem", fontWeight: 600, color: s.color }}>{s.label}</div>
                    <div style={{ fontSize: "0.6rem", opacity: 0.5 }}>{s.range}</div>
                  </div>
                ))}
              </div>
            </GlassCard>
          )}

          {/* Channel Analysis */}
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "1rem", marginBottom: "1.5rem" }}>
            <div className="detail-card" style={{ textAlign: "center" }}>
              <h3>{t("wifi.ghz24")}</h3>
              {renderChannelBar(channels24, data.recommended_2ghz)}
              <p style={{ marginTop: 8, fontSize: "0.8rem" }}>
                {t("wifi.bestChannel")} <strong style={{ color: "var(--success)" }}>{data.recommended_2ghz}</strong>
              </p>
              <ChannelOverlapChart networks={data.networks} />
            </div>
            <div className="detail-card" style={{ textAlign: "center" }}>
              <h3>{t("wifi.ghz5")}</h3>
              {renderChannelBar(channels5, data.recommended_5ghz)}
              <p style={{ marginTop: 8, fontSize: "0.8rem" }}>
                {t("wifi.bestChannel")} <strong style={{ color: "var(--success)" }}>{data.recommended_5ghz}</strong>
              </p>
            </div>
          </div>

          {/* Digital Fence — Nearby Networks */}
          <div className="detail-card">
            <h3 style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <Radio size={16} /> {t("wifi.digitalFence")} ({data.networks.length})
            </h3>
            <div style={{ overflowX: "auto" }}>
              <table className="glass-table" style={{ width: "100%" }}>
                <thead>
                  <tr>
                    <th>{t("wifi.ssid")}</th>
                    <th>{t("wifi.signal")}</th>
                    <th>{t("wifi.channel")}</th>
                    <th>{t("wifi.encryption")}</th>
                    <th>{t("table.vendor")}</th>
                    <th>{t("wifi.bssid")}</th>
                  </tr>
                </thead>
                <tbody>
                  {[...data.networks].sort((a, b) => b.signal_dbm - a.signal_dbm).map((net) => (
                    <tr key={net.bssid} style={net.is_connected ? { background: "rgba(74,222,128,0.1)" } : undefined}>
                      <td>
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          <SignalGauge dbm={net.signal_dbm} size={36} />
                          <div>
                            <strong>{net.ssid || t("wifi.hidden")}</strong>
                            {net.is_connected && <span style={{ display: "inline-flex", alignItems: "center", gap: 3, marginLeft: 6, fontSize: "0.65rem", color: "var(--success)" }}><CheckCircle size={12} /> {t("wifi.connected")}</span>}
                          </div>
                        </div>
                      </td>
                      <td>
                        <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                          <SignalStrength dbm={net.signal_dbm} />
                        </div>
                      </td>
                      <td>
                        <span style={{ fontWeight: 500 }}>{net.channel}</span>
                        <span style={{ fontSize: "0.6rem", opacity: 0.5, marginLeft: 4 }}>
                          {net.frequency_mhz >= 5000 ? "5G" : "2.4G"}
                        </span>
                      </td>
                      <td>
                        <span style={{
                          fontSize: "0.7rem",
                          padding: "2px 6px",
                          borderRadius: 4,
                          background: net.encryption === "Open" ? "rgba(239,68,68,0.15)" : "rgba(74,222,128,0.15)",
                          color: net.encryption === "Open" ? "var(--danger)" : "var(--success)",
                        }}>
                          {net.encryption || "Open"}
                        </span>
                      </td>
                      <td style={{ fontSize: "0.75rem", opacity: 0.7 }}>{vendors.get(net.bssid) || "—"}</td>
                      <td className="mono" style={{ fontSize: "0.7rem", opacity: 0.6 }}>{net.bssid}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </>
      )}

      {!data && !loading && !error && (
        <div className="empty-state"><Wifi size={40} /><p>{t("wifi.noData")}</p></div>
      )}
    </div>
  );
}
