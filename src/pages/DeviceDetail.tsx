import { useState, useEffect, useRef } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { useScan } from "../context/ScanContext";
import { ArrowLeft, Wifi, Globe, Shield, Cpu, Loader, AlertCircle, Zap, Clock, Calendar, Activity, RefreshCw, Check, Pencil, NotebookPen } from "lucide-react";
import type { Device, Port, PresenceEvent } from "../types";
import { DeviceTypeIcon, VendorLogo, OsIcon } from "../components/icons";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";
import { getDeviceTypeLabel } from "../components/deviceColumns";
import IpAddress from "../components/IpAddress";

export default function DeviceDetail() {
  const { t } = useTranslation();
  const { ip } = useParams<{ ip: string }>();
  const navigate = useNavigate();
  const { devices, scanHost, patchDevice, selectedInterface } = useScan();
  const [device, setDevice] = useState<Device | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [wolSent, setWolSent] = useState(false);
  const [customPorts, setCustomPorts] = useState("");
  const [customPortResults, setCustomPortResults] = useState<Port[]>([]);
  const [scanningPorts, setScanningPorts] = useState(false);
  const scannedRef = useRef<string | null>(null);
  const [editingName, setEditingName] = useState(false);
  const [customName, setCustomName] = useState("");
  const [editingNotes, setEditingNotes] = useState(false);
  const [notes, setNotes] = useState("");
  const [presenceEvents, setPresenceEvents] = useState<PresenceEvent[]>([]);

  useEffect(() => {
    if (!ip) return;
    let cancelled = false;
    // Seed from context if available
    const existing = devices.find((d) => d.ip === ip);
    if (existing) {
      setDevice(existing);
      setCustomName(existing.custom_name || "");
      setNotes(existing.notes || "");
    }
    // Only auto-scan when opening a device directly (no cached record).
    if (!existing && scannedRef.current !== ip) {
      scannedRef.current = ip;
      doScan(ip);
    }
    // Load presence history for this device
    invoke<PresenceEvent[]>("get_presence_history", { ip, limit: 20 })
      .then((events) => { if (!cancelled) setPresenceEvents(events); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [ip]);

  async function doScan(targetIp: string) {
    setLoading(true);
    setError(null);
    try {
      const result = await scanHost(targetIp);
      setDevice(result);
      setCustomName(result.custom_name || "");
      setNotes(result.notes || "");
    } catch (e) {
      setError(t("deviceDetail.failedScan", { ip: targetIp, error: String(e) }));
    } finally {
      setLoading(false);
    }
  }

  async function saveCustomName() {
    if (!ip) return;
    try {
      const nextName = customName || null;
      // Preserve notes: the backend update writes both columns.
      const currentNotes = device?.notes ?? null;
      await invoke("update_device_custom_fields", { ip, customName: nextName, notes: currentNotes });
      setDevice(d => d ? { ...d, custom_name: nextName } : d);
      patchDevice(ip, { custom_name: nextName });
      setEditingName(false);
    } catch (e) {
      setError(String(e));
    }
  }

  async function saveNotes() {
    if (!ip) return;
    try {
      const nextNotes = notes || null;
      // Preserve custom name: the backend update writes both columns.
      const currentName = device?.custom_name ?? null;
      await invoke("update_device_custom_fields", { ip, customName: currentName, notes: nextNotes });
      setDevice(d => d ? { ...d, notes: nextNotes } : d);
      patchDevice(ip, { notes: nextNotes });
      setEditingNotes(false);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleWakeOnLan() {
    if (!device?.mac) return;
    try {
      await invoke("wake_on_lan", { mac: device.mac });
      setWolSent(true);
      setTimeout(() => setWolSent(false), 3000);
    } catch (e) {
      setError(t("deviceDetail.wolFailed", { error: String(e) }));
    }
  }

  async function handleCustomPortScan() {
    if (!customPorts.trim() || !ip) return;
    const ports = customPorts
      .split(/[,\s]+/)
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => !isNaN(n) && n > 0 && n <= 65535);
    if (ports.length === 0) {
      setError(t("deviceDetail.invalidPorts"));
      return;
    }

    setScanningPorts(true);
    setError(null);
    try {
      const iface = selectedInterface || { name: "", ip: "0.0.0.0", netmask: "255.255.255.0", gateway: null, mac: null, is_up: true, is_loopback: false, iface_type: "unknown" as const };
      const results = await invoke<Port[]>("scan_custom_ports", { interface: iface, ip, ports });
      setCustomPortResults(results);
    } catch (e) {
      setError(t("deviceDetail.portScanFailed", { error: String(e) }));
    } finally {
      setScanningPorts(false);
    }
  }

  async function handleUdpScan() {
    if (!ip) return;
    setScanningPorts(true);
    setError(null);
    try {
      const results = await invoke<Port[]>("scan_udp_ports", { ip });
      setCustomPortResults(results);
    } catch (e) {
      setError(t("deviceDetail.udpScanFailed", { error: String(e) }));
    } finally {
      setScanningPorts(false);
    }
  }

  if (loading && !device) {
    return (
      <div className="loading">
        <Loader size={18} className="spin" />
        <span>{t("deviceDetail.scanning", { ip: ip || "" })}</span>
      </div>
    );
  }

  if (error && !device) {
    return (
      <div className="error-state">
        <AlertCircle size={48} />
        <p>{error}</p>
        <button className="btn btn-primary" onClick={() => ip && doScan(ip)}>{t("common.retry")}</button>
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> {t("common.back")}
        </button>
      </div>
    );
  }

  if (!device) {
    return (
      <div className="loading">
        <span>{t("deviceDetail.notFound")}</span>
      </div>
    );
  }

  return (
    <PullToRefresh onRefresh={() => (ip ? doScan(ip) : Promise.resolve())}>
    <div className="device-detail">
      <header className="page-header">
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> {t("common.back")}
        </button>
        {editingName ? (
          <div className="inline-edit">
            <input
              type="text"
              value={customName}
              onChange={(e) => setCustomName(e.target.value)}
              onKeyDown={(e) => { if (e.key === 'Enter') saveCustomName(); if (e.key === 'Escape') setEditingName(false); }}
              autoFocus
              placeholder={device.hostname || device.ip}
            />
            <button className="btn btn-sm" onClick={saveCustomName} aria-label={t("deviceDetail.saveName")}><Check size={14} /></button>
          </div>
        ) : (
          <h2 tabIndex={0} role="button" onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { setCustomName(device.custom_name || ""); setEditingName(true); } }} onClick={() => { setCustomName(device.custom_name || ""); setEditingName(true); }} style={{ cursor: 'pointer' }} title={t("deviceDetail.clickToRename")}>
            {device.custom_name || device.hostname || device.ip}
            <Pencil className="edit-icon" size={13} style={{ marginLeft: 6, opacity: 0.4, verticalAlign: "middle" }} />
          </h2>
        )}
        {loading && <Loader size={16} className="spin" />}
        {!isAndroid && (
          <button className="btn btn-secondary" onClick={() => ip && doScan(ip)} disabled={loading} title={t("common.refresh")}>
            <RefreshCw size={16} className={loading ? "spin" : ""} /> {t("common.refresh")}
          </button>
        )}
        <button className="btn btn-secondary" onClick={() => navigate(`/devices/${ip}/history`)} title={t("deviceHistory.title")}>
          <Clock size={16} /> {t("deviceDetail.history")}
        </button>
        {device.mac && (
          <button
            className="btn btn-primary btn-wake"
            onClick={handleWakeOnLan}
            disabled={wolSent}
            title={t("deviceDetail.wakeOnLanTitle", { mac: device.mac })}
          >
            <Zap size={16} />
            {wolSent ? t("deviceDetail.wakeOnLanSent") : t("deviceDetail.wakeOnLan")}
          </button>
        )}
      </header>

      <div className="detail-grid">
        <motion.div
          className="detail-card"
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ delay: 0 }}
        >
          <h3><Wifi size={16} /> {t("deviceDetail.network")}</h3>
          <dl>
            <dt>{t("deviceDetail.ipAddress")}</dt>
            <dd><IpAddress ip={device.ip} netmask={selectedInterface?.netmask} /></dd>
            <dt>{t("deviceDetail.macAddress")}</dt>
            <dd className="mono">{device.mac || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.hostname")}</dt>
            <dd>{device.hostname || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.status")}</dt>
            <dd><span className={`status ${device.status}`}>{device.status}</span></dd>
            <dt>{t("deviceDetail.latency")}</dt>
            <dd>{device.rtt_ms ? `${device.rtt_ms.toFixed(1)} ms` : t("common.na")}</dd>
            {device.first_seen && (
              <>
                <dt><Calendar size={12} style={{ marginRight: 4 }} />{t("deviceDetail.firstSeen")}</dt>
                <dd style={{ fontSize: "0.85rem" }}>{new Date(device.first_seen * 1000).toLocaleString()}</dd>
              </>
            )}
            {device.last_seen && (
              <>
                <dt><Clock size={12} style={{ marginRight: 4 }} />{t("deviceDetail.lastSeen")}</dt>
                <dd style={{ fontSize: "0.85rem" }}>{new Date(device.last_seen * 1000).toLocaleString()}</dd>
              </>
            )}
          </dl>
        </motion.div>

        <motion.div
          className="detail-card"
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ delay: 0.08 }}
        >
          <h3><Cpu size={16} /> {t("deviceDetail.device")}</h3>
          <dl>
            <dt>{t("deviceDetail.vendor")}</dt>
            <dd style={{ display: "flex", alignItems: "center", gap: "6px" }}>
              {device.vendor && <VendorLogo vendor={device.vendor} size={28} />}
              {device.vendor || t("common.unknown")}
            </dd>
            {device.device_model && (
              <>
                <dt>{t("deviceDetail.model") || "Model"}</dt>
                <dd><span className="badge model-badge">{device.device_model}</span></dd>
              </>
            )}
            {device.http_title && (
              <>
                <dt>{t("deviceDetail.webTitle")}</dt>
                <dd>{device.http_title}</dd>
              </>
            )}
            {device.http_server && (
              <>
                <dt>{t("deviceDetail.webServer")}</dt>
                <dd className="mono">{device.http_server}</dd>
              </>
            )}
            {device.upnp_model_name && (
              <>
                <dt>{t("deviceDetail.upnpModel")}</dt>
                <dd>{device.upnp_model_name}{device.upnp_friendly_name ? ` (${device.upnp_friendly_name})` : ""}</dd>
              </>
            )}
            {device.netbios_name && (
              <>
                <dt>{t("deviceDetail.netbiosName")}</dt>
                <dd>{device.netbios_name}</dd>
              </>
            )}
            {device.snmp_sys_descr && (
              <>
                <dt>{t("deviceDetail.snmpDescr")}</dt>
                <dd title={device.snmp_sys_descr} style={{ maxWidth: 360, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{device.snmp_sys_descr}</dd>
              </>
            )}
            <dt>{t("deviceDetail.type")}</dt>
            <dd style={{ display: "flex", alignItems: "center", gap: "6px" }}>
              <DeviceTypeIcon type={device.device_type} size={16} />
              <span className="badge">{getDeviceTypeLabel(device.device_type, t)}</span>
            </dd>
            <dt>{t("deviceDetail.osGuess")}</dt>
            <dd style={{ display: "flex", alignItems: "center", gap: "6px" }}>
              {device.os_guess && <OsIcon os={device.os_guess} size={16} />}
              {device.os_guess || t("common.unknown")}
            </dd>
            <dt>{t("deviceDetail.gateway")}</dt>
            <dd>{device.is_gateway ? t("common.yes") : t("common.no")}</dd>
            {device.is_openfing_agent && (
              <>
                <dt>{t("deviceDetail.openfingAgent")}</dt>
                <dd><span className="badge agent">{t("devices.openfingAgent")}</span></dd>
              </>
            )}
            {device.agent_id && (
              <>
                <dt>{t("deviceDetail.agentId")}</dt>
                <dd className="mono">{device.agent_id}</dd>
              </>
            )}
            {device.agent_version && (
              <>
                <dt>{t("deviceDetail.agentVersion")}</dt>
                <dd>{device.agent_version}</dd>
              </>
            )}
          </dl>
        </motion.div>
      </div>

      {/* Notes Section */}
      <motion.div
        className="detail-card notes-card"
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ delay: 0.2 }}
        style={{ marginTop: '1rem' }}
      >
        <h3><NotebookPen size={16} /> {t("deviceDetail.notes")}</h3>
        {editingNotes ? (
          <div>
            <textarea
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              rows={4}
              placeholder={t("deviceDetail.addNotes")}
              style={{ width: '100%', background: 'rgba(255,255,255,0.05)', border: '1px solid rgba(255,255,255,0.15)', borderRadius: 8, padding: '0.5rem', color: 'inherit', resize: 'vertical' }}
            />
            <div style={{ marginTop: '0.5rem', display: 'flex', gap: '0.5rem' }}>
              <button className="btn btn-primary" onClick={saveNotes}>{t("deviceDetail.save")}</button>
              <button className="btn" onClick={() => setEditingNotes(false)}>{t("deviceDetail.cancel")}</button>
            </div>
          </div>
        ) : (
          <p
            tabIndex={0}
            role="button"
            onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { setNotes(device.notes || ""); setEditingNotes(true); } }}
            onClick={() => { setNotes(device.notes || ""); setEditingNotes(true); }}
            style={{ cursor: 'pointer', minHeight: '2rem', opacity: device.notes ? 1 : 0.5 }}
          >
            {device.notes || t("deviceDetail.clickToAddNotes")}
          </p>
        )}
      </motion.div>

      {/* Security Indicator */}
      {device.open_ports.length > 0 && (() => {
        const riskyPorts = device.open_ports.filter((p) => [21, 23, 135, 139, 445, 3389, 5900, 6379, 27017, 1433, 3306, 5432, 11211].includes(p.number));
        const riskLevel = riskyPorts.length >= 3 ? "high" : riskyPorts.length >= 1 ? "medium" : "low";
        const riskColor = riskLevel === "high" ? "var(--danger)" : riskLevel === "medium" ? "var(--warning)" : "var(--success)";
        return (
          <motion.div
            className="detail-card"
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ delay: 0.22 }}
            style={{ marginTop: '1rem', borderLeft: `3px solid ${riskColor}` }}
          >
            <h3><Shield size={16} style={{ color: riskColor }} /> {t("deviceDetail.securityStatus")}</h3>
            <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
              <span style={{ fontSize: "1.2rem", fontWeight: 700, color: riskColor }}>
                {riskyPorts.length === 0 ? t("deviceDetail.secure") : t("deviceDetail.riskyPorts", { count: riskyPorts.length })}
              </span>
            </div>
            {riskyPorts.length > 0 && (
              <div style={{ marginTop: 8, display: "flex", flexWrap: "wrap", gap: 4 }}>
                {riskyPorts.map((p) => (
                  <span key={p.number} className="badge" style={{ background: "rgba(239,68,68,0.15)", color: "var(--danger)", fontSize: "0.7rem" }}>
                    :{p.number} {p.service || ""}
                  </span>
                ))}
              </div>
            )}
          </motion.div>
        );
      })()}

      {/* Presence History */}
      {presenceEvents.length > 0 && (
        <motion.div
          className="detail-card"
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ delay: 0.25 }}
          style={{ marginTop: '1rem' }}
        >
          <h3><Activity size={16} /> {t("deviceDetail.presenceHistory")}</h3>
          <div style={{ maxHeight: 200, overflowY: "auto" }}>
            {presenceEvents.map((evt) => (
              <div key={evt.id} style={{ display: "flex", alignItems: "center", gap: 8, padding: "4px 0", borderBottom: "1px solid rgba(255,255,255,0.05)" }}>
                <span style={{
                  width: 8, height: 8, borderRadius: "50%",
                  background: evt.event_type === "online" ? "var(--success)" : "var(--danger)",
                  flexShrink: 0,
                }} />
                <span style={{ fontSize: "0.8rem", fontWeight: 500, color: evt.event_type === "online" ? "var(--success)" : "var(--danger)" }}>
                  {evt.event_type === "online" ? t("presence.arrived") : t("presence.left")}
                </span>
                <span style={{ fontSize: "0.75rem", opacity: 0.6, marginLeft: "auto" }}>
                  {new Date(evt.timestamp * 1000).toLocaleString()}
                </span>
              </div>
            ))}
          </div>
        </motion.div>
      )}

      {device.open_ports.length > 0 && (
        <div className="ports-section">
          <h3><Globe size={16} /> {t("deviceDetail.openPorts", { count: device.open_ports.length })}</h3>
          <GlassTable
            className="port-table"
            columns={[
              { key: "port", header: t("table.port"), width: 70, priority: 1, render: (p) => <span className="mono">{p.number}</span> },
              { key: "proto", header: t("table.protocol"), width: 80, priority: 1, render: (p) => p.protocol },
              { key: "state", header: t("table.state"), priority: 1, render: (p) => <span className={`port-state ${p.state}`}>{p.state}</span> },
              { key: "service", header: t("table.service"), priority: 2, render: (p) => p.service || "-" },
              { key: "banner", header: t("table.banner"), priority: 3, render: (p) => <span className="banner">{p.banner || "-"}</span> },
            ] as Column<Port>[]}
            data={device.open_ports}
            rowKey={(p) => `${p.number}-${p.protocol}`}
          />
        </div>
      )}

      {device.services.length > 0 && (
        <div className="services-section">
          <h3><Shield size={16} /> {t("deviceDetail.services", { count: device.services.length })}</h3>
          <div className="service-list">
            {device.services.map((svc, i) => (
              <motion.div
                key={`${svc.port}-${svc.name}`}
                className="service-item"
                initial={{ opacity: 0, x: -8 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ delay: i * 0.05 }}
              >
                <span className="service-name">{svc.name}</span>
                <span className="mono">{svc.port}/{svc.protocol}</span>
                {svc.version && <span className="service-version">{svc.version}</span>}
              </motion.div>
            ))}
          </div>
        </div>
      )}

      {/* Custom port scan */}
      <div className="custom-port-section">
        <h3><Globe size={16} /> {t("deviceDetail.customPortScan")}</h3>
        <div className="custom-port-controls">
          <input
            type="text"
            value={customPorts}
            onChange={(e) => setCustomPorts(e.target.value)}
            placeholder={t("deviceDetail.portPlaceholder")}
            className="custom-port-input"
          />
          <button
            className="btn btn-primary"
            onClick={handleCustomPortScan}
            disabled={scanningPorts}
          >
            {scanningPorts ? t("deviceDetail.scanningPorts") : t("deviceDetail.scanTcp")}
          </button>
          <button
            className="btn btn-secondary"
            onClick={handleUdpScan}
            disabled={scanningPorts}
          >
            {scanningPorts ? t("deviceDetail.scanningPorts") : t("deviceDetail.scanUdp")}
          </button>
        </div>
        {customPortResults.length > 0 && (
          <GlassTable
            className="port-table"
            columns={[
              { key: "port", header: t("table.port"), width: 70, priority: 1, render: (p) => <span className="mono">{p.number}</span> },
              { key: "proto", header: t("table.protocol"), width: 80, priority: 1, render: (p) => p.protocol },
              { key: "state", header: t("table.state"), priority: 1, render: (p) => <span className={`port-state ${p.state}`}>{p.state}</span> },
              { key: "service", header: t("table.service"), priority: 2, render: (p) => p.service || "-" },
              { key: "banner", header: t("table.banner"), priority: 3, render: (p) => <span className="banner">{p.banner || "-"}</span> },
            ] as Column<Port>[]}
            data={customPortResults}
            rowKey={(p) => `${p.number}-${p.protocol}`}
          />
        )}
      </div>
    </div>
    </PullToRefresh>
  );
}
