import { useState, useMemo } from "react";
import { useNavigate } from "react-router-dom";
import { useScan } from "../context/ScanContext";
import { Search, Monitor, AlertCircle, Download } from "lucide-react";
import { DeviceTypeIcon, VendorLogo, OsIcon } from "../components/icons";
import type { Device } from "../types";
import StatusPulse from "../components/StatusPulse";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import { useTranslation, type TranslationKey } from "../i18n";

const DEVICE_TYPE_KEYS: Record<string, TranslationKey> = {
  router: "deviceType.router",
  desktop: "deviceType.desktop",
  laptop: "deviceType.laptop",
  smartphone: "deviceType.smartphone",
  tablet: "deviceType.tablet",
  smarttv: "deviceType.smartTV",
  smart_tv: "deviceType.smartTV",
  "smart tv": "deviceType.smartTV",
  printer: "deviceType.printer",
  iot: "deviceType.iot",
  camera: "deviceType.camera",
  gameconsole: "deviceType.gameConsole",
  game_console: "deviceType.gameConsole",
  "game console": "deviceType.gameConsole",
  server: "deviceType.server",
  networkdevice: "deviceType.networkDevice",
  network_device: "deviceType.networkDevice",
  "network device": "deviceType.networkDevice",
  wearable: "deviceType.wearable",
  speaker: "deviceType.speaker",
  nas: "deviceType.nas",
  unknown: "deviceType.unknown",
};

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

export default function Devices() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { devices, scanning, error, startScan, clearError } = useScan();
  const [searchQuery, setSearchQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState("all");

  const typeLabel = (type: string): string => {
    const key = DEVICE_TYPE_KEYS[type.toLowerCase()];
    return key ? t(key) : type;
  };

  // Derive unique device types from current device list
  const deviceTypes = useMemo(() => {
    const types = new Set(devices.map(d => d.device_type));
    return Array.from(types).sort();
  }, [devices]);

  const filteredDevices = useMemo(() => devices.filter((d) => {
    // Type filter
    if (typeFilter !== "all" && d.device_type !== typeFilter) return false;
    // Text search
    const q = searchQuery.toLowerCase();
    return (
      d.ip.includes(q) ||
      (d.hostname && d.hostname.toLowerCase().includes(q)) ||
      (d.vendor && d.vendor.toLowerCase().includes(q)) ||
      (d.device_model && d.device_model.toLowerCase().includes(q)) ||
      (d.custom_name && d.custom_name.toLowerCase().includes(q))
    );
  }), [devices, searchQuery, typeFilter]);

  const columns: Column<Device>[] = [
    {
      key: "icon", header: "", width: 58, priority: 1,
      render: (d) => (
        <div className="device-type-cell" title={typeLabel(d.device_type)}>
          <span className="device-icon-sm">
            <DeviceTypeIcon type={d.device_type} size={20} />
          </span>
        </div>
      ),
    },
    {
      key: "name", header: t("table.hostname"), priority: 1,
      render: (d) => (
        <div className="device-name-cell">
          <StatusPulse online={d.status === "online"} />
          <span>{d.custom_name || d.device_model || d.hostname || "—"}</span>
          {d.is_gateway && <span className="badge gateway">{t("devices.gateway")}</span>}
        </div>
      ),
    },
    { key: "ip", header: t("table.ipAddress"), width: 130, priority: 1, render: (d) => <span className="mono">{d.ip}</span> },
    { key: "mac", header: t("table.macAddress"), width: 150, priority: 3, render: (d) => <span className="mono">{d.mac || "—"}</span> },
    {
      key: "vendor", header: t("table.vendor"), width: 156, priority: 2,
      render: (d) => (
        <div className="vendor-cell">
          {d.vendor && (
            <span className="logo-tile vendor-tile">
              <VendorLogo vendor={d.vendor} size={20} />
            </span>
          )}
          <span className="vendor-name">{d.vendor || "—"}</span>
        </div>
      ),
    },
    {
      key: "os", header: "OS", width: 126, priority: 3,
      render: (d) => (
        <div className="os-cell">
          {d.os_guess && (
            <span className="logo-tile os-tile">
              <OsIcon os={d.os_guess} size={20} />
            </span>
          )}
          <span className="os-name">{d.os_guess || "—"}</span>
        </div>
      ),
    },
    {
      key: "status", header: t("table.status"), width: 76, priority: 1,
      render: (d) => (
        <span
          className="status-dot"
          style={{ background: d.status === "online" ? "var(--success)" : "var(--text-muted)" }}
          title={d.status}
        />
      ),
    },
  ];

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
          {deviceTypes.length > 1 && (
            <select
              className="header-select"
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value)}
              aria-label={t("table.type")}
            >
              <option value="all">{t("common.all")}</option>
              {deviceTypes.map(dt => <option key={dt} value={dt}>{typeLabel(dt)}</option>)}
            </select>
          )}
          <button className="btn btn-primary" onClick={startScan} disabled={scanning}>
            {scanning ? t("devices.scanning") : t("common.scan")}
          </button>
          {devices.length > 0 && (
            <div className="export-buttons">
              <button className="btn btn-secondary" onClick={() => exportCSV(devices)} title={t("devices.exportCsv")}>
                <Download size={13} /> CSV
              </button>
              <button className="btn btn-secondary" onClick={() => exportJSON(devices)} title={t("devices.exportJson")}>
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

      {filteredDevices.length === 0 ? (
        <div className="empty-state">
          <Monitor size={40} />
          <p>{scanning ? t("devices.scanningNetwork") : t("devices.noDevices")}</p>
        </div>
      ) : (
        <GlassTable
          className="devices-table"
          columns={columns}
          data={filteredDevices}
          rowKey={(d) => d.ip}
          onRowClick={(d) => navigate(`/devices/${d.ip}`)}
        />
      )}
    </div>
  );
}
