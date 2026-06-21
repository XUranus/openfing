import { useState, useEffect, useCallback } from "react";
import { useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { useScan } from "../context/ScanContext";
import { Search, Monitor, Smartphone, Tv, Router, Camera, Printer, Gamepad2, Server, HardDrive, HelpCircle, AlertCircle, Download, ShieldOff, Ban } from "lucide-react";
import type { Device, BlockedDevice } from "../types";
import StatusPulse from "../components/StatusPulse";
import { useTranslation } from "../i18n";

function csvEscape(value: string): string {
  if (value.includes(",") || value.includes('"') || value.includes("\n")) {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return value;
}

function exportCSV(devices: Device[]) {
  const header = "IP,MAC,Hostname,Vendor,Type,OS,Status,Gateway,Ports\n";
  const rows = devices.map(d =>
    [d.ip, d.mac || "", d.hostname || "", d.vendor || "", d.device_type, d.os_guess || "", d.status, d.is_gateway, d.open_ports.length]
      .map(v => csvEscape(String(v)))
      .join(",")
  ).join("\n");
  downloadFile(header + rows, "openfing-devices.csv", "text/csv");
}

function exportJSON(devices: Device[]) {
  const json = JSON.stringify(devices, null, 2);
  downloadFile(json, "openfing-devices.json", "application/json");
}

function downloadFile(content: string, filename: string, mimeType: string) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

function getDeviceIcon(type: string) {
  const t = type.toLowerCase();
  switch (t) {
    case "router": return <Router size={16} />;
    case "desktop":
    case "laptop": return <Monitor size={16} />;
    case "smartphone":
    case "tablet": return <Smartphone size={16} />;
    case "smarttv":
    case "smart tv":
    case "smart_tv": return <Tv size={16} />;
    case "printer": return <Printer size={16} />;
    case "camera": return <Camera size={16} />;
    case "gameconsole":
    case "game console":
    case "game_console": return <Gamepad2 size={16} />;
    case "server": return <Server size={16} />;
    case "iot":
    case "iot device": return <HardDrive size={16} />;
    case "networkdevice":
    case "network device":
    case "network_device": return <Router size={16} />;
    default: return <HelpCircle size={16} />;
  }
}

function getSignalStrength(rttMs?: number): number {
  if (!rttMs) return 0;
  if (rttMs < 5) return 3;
  if (rttMs < 20) return 2;
  return 1;
}

function SignalBars({ rtt }: { rtt?: number }) {
  const strength = getSignalStrength(rtt);
  return (
    <div className="signal-bars">
      {[1, 2, 3].map((i) => (
        <div
          key={i}
          className={`signal-bar ${i <= strength ? "active" : ""}`}
          style={{ height: `${4 + i * 3}px` }}
        />
      ))}
    </div>
  );
}

export default function Devices() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { devices, scanning, error, startScan, clearError } = useScan();
  const [searchQuery, setSearchQuery] = useState("");
  const [blockedDevices, setBlockedDevices] = useState<Set<string>>(new Set());

  const loadBlocked = useCallback(async () => {
    try {
      const blocked = await invoke<BlockedDevice[]>("get_blocked_devices");
      setBlockedDevices(new Set(blocked.map((b) => b.ip)));
    } catch (e) {
      console.error("Failed to load blocked devices:", e);
    }
  }, []);

  useEffect(() => {
    loadBlocked();
  }, [loadBlocked]);

  async function handleBlock(e: React.MouseEvent, device: Device) {
    e.stopPropagation();
    const name = device.hostname || device.vendor || device.ip;
    if (!window.confirm(t("devices.blockConfirm", { name, ip: device.ip }))) return;
    try {
      await invoke("block_device", { ip: device.ip, mac: device.mac });
      setBlockedDevices((prev) => new Set([...prev, device.ip]));
    } catch (e) {
      console.error("Failed to block device:", e);
    }
  }

  async function handleUnblock(e: React.MouseEvent, ip: string) {
    e.stopPropagation();
    try {
      await invoke("unblock_device", { ip });
      setBlockedDevices((prev) => {
        const next = new Set(prev);
        next.delete(ip);
        return next;
      });
    } catch (e) {
      console.error("Failed to unblock device:", e);
    }
  }

  const filteredDevices = devices.filter((d) => {
    const q = searchQuery.toLowerCase();
    return (
      d.ip.includes(q) ||
      (d.hostname && d.hostname.toLowerCase().includes(q)) ||
      (d.vendor && d.vendor.toLowerCase().includes(q))
    );
  });

  return (
    <div className="devices-page">
      <header className="page-header">
        <h2>{t("devices.title", { count: devices.length })}</h2>
        <div className="header-actions">
          <div className="search-box">
            <Search size={14} />
            <input
              type="text"
              placeholder={t("devices.search")}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          <button className="btn btn-primary" onClick={startScan} disabled={scanning}>
            {scanning ? t("devices.scanning") : t("common.scan")}
          </button>
          {devices.length > 0 && (
            <div className="export-buttons">
              <button className="btn-export" onClick={() => exportCSV(devices)} title={t("devices.exportCsv")}>
                <Download size={13} /> CSV
              </button>
              <button className="btn-export" onClick={() => exportJSON(devices)} title={t("devices.exportJson")}>
                <Download size={13} /> JSON
              </button>
            </div>
          )}
        </div>
      </header>

      {error && (
        <div className="error-banner">
          <AlertCircle size={14} />
          <span>{error}</span>
          <button className="error-dismiss" onClick={clearError}>×</button>
        </div>
      )}

      <div className="device-list">
        {filteredDevices.length === 0 ? (
          <div className="empty-state">
            <Monitor size={40} />
            <p>{scanning ? t("devices.scanningNetwork") : t("devices.noDevices")}</p>
          </div>
        ) : (
          filteredDevices.map((device, i) => (
            <motion.div
              key={device.ip}
              className="device-card"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.2, delay: Math.min(i * 0.04, 0.5), ease: [0.25, 0.1, 0.25, 1] }}
              onClick={() => navigate(`/devices/${device.ip}`)}
            >
              <div className="device-icon">{getDeviceIcon(device.device_type)}</div>
              <div className="device-info">
                <div className="device-name">
                  <StatusPulse online={device.status === "online"} />
                  {device.hostname || device.ip}
                  {device.is_gateway && <span className="badge gateway">{t("devices.gateway")}</span>}
                  {device.open_ports.length > 0 && (
                    <span className="badge">{t("devices.portsCount", { count: device.open_ports.length })}</span>
                  )}
                </div>
                <div className="device-meta">
                  <span className="mono">{device.ip}</span>
                  {device.mac && <span className="mono">{device.mac}</span>}
                  {device.vendor && <span>{device.vendor}</span>}
                </div>
              </div>
              <div className="device-status">
                <SignalBars rtt={device.rtt_ms ?? undefined} />
                <span className={`status ${device.status}`}>{device.status}</span>
                {device.rtt_ms && <span className="rtt">{device.rtt_ms.toFixed(1)}ms</span>}
                {blockedDevices.has(device.ip) ? (
                  <button
                    className="btn-sm btn-unblock"
                    onClick={(e) => handleUnblock(e, device.ip)}
                    title="Unblock device"
                  >
                    <ShieldOff size={12} /> {t("devices.unblock")}
                  </button>
                ) : (
                  <button
                    className="btn-sm btn-block"
                    onClick={(e) => handleBlock(e, device)}
                    title="Block device"
                  >
                    <Ban size={12} /> {t("devices.block")}
                  </button>
                )}
              </div>
            </motion.div>
          ))
        )}
      </div>
    </div>
  );
}
