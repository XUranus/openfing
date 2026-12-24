import { useState, useMemo } from "react";
import { useNavigate } from "react-router-dom";
import { useScan } from "../context/ScanContext";
import { Search, Monitor, AlertCircle, Download, SlidersHorizontal, ChevronDown } from "lucide-react";
import type { Device } from "../types";
import GlassTable from "../components/GlassTable";
import { useTranslation } from "../i18n";
import { isAndroid } from "../utils/platform";
import AdaptiveSelect from "../components/AdaptiveSelect";
import PullToRefresh from "../components/PullToRefresh";
import { useDeviceColumns, getDeviceTypeLabel } from "../components/deviceColumns";
import ElevationBanner from "../components/ElevationBanner";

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
  const { devices, scanning, error, startScan, clearError, selectedInterface } = useScan();
  const [searchQuery, setSearchQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState("all");
  const [showMobileTools, setShowMobileTools] = useState(false);

  const typeLabel = (type: string): string => getDeviceTypeLabel(type, t);
  const columns = useDeviceColumns(isAndroid, selectedInterface?.netmask);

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

  return (
    <PullToRefresh onRefresh={() => (scanning ? Promise.resolve() : startScan())}>
    <div className="devices-page">
      <header className="page-header devices-header">
        <h2>{t("devices.title", { count: devices.length })}</h2>
        {isAndroid ? (
          <div className="devices-mobile-toolbar">
            <div className="search-box devices-mobile-search">
              <Search size={15} />
              <input
                type="text"
                placeholder={t("devices.search")}
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
              />
            </div>
            <div className="devices-mobile-actions">
              <button className="btn btn-primary devices-mobile-scan" onClick={startScan} disabled={scanning}>
                {scanning ? t("devices.scanning") : t("common.scan")}
              </button>
              <button
                className={`btn btn-secondary devices-mobile-toggle ${showMobileTools ? "active" : ""}`}
                onClick={() => setShowMobileTools((v) => !v)}
                aria-expanded={showMobileTools}
              >
                <SlidersHorizontal size={15} />
                {t("devices.filtersExport")}
                <ChevronDown size={15} className={showMobileTools ? "chevron-up" : ""} />
              </button>
            </div>
            {showMobileTools && (
              <div className="devices-mobile-panel">
                {deviceTypes.length > 1 && (
                  <AdaptiveSelect
                    className="header-select devices-mobile-filter"
                    value={typeFilter}
                    onChange={setTypeFilter}
                    ariaLabel={t("table.type")}
                    options={[
                      { value: "all", label: t("common.all") },
                      ...deviceTypes.map(dt => ({ value: dt, label: typeLabel(dt) })),
                    ]}
                  />
                )}
                {devices.length > 0 && (
                  <div className="export-buttons devices-mobile-export">
                    <button className="btn btn-secondary" onClick={() => exportCSV(devices)} title={t("devices.exportCsv")}>
                      <Download size={13} /> CSV
                    </button>
                    <button className="btn btn-secondary" onClick={() => exportJSON(devices)} title={t("devices.exportJson")}>
                      <Download size={13} /> JSON
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>
        ) : (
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
              <AdaptiveSelect
                className="header-select"
                value={typeFilter}
                onChange={setTypeFilter}
                ariaLabel={t("table.type")}
                options={[
                  { value: "all", label: t("common.all") },
                  ...deviceTypes.map(dt => ({ value: dt, label: typeLabel(dt) })),
                ]}
              />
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
        )}
      </header>

      <ElevationBanner />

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
          className={`devices-table ${isAndroid ? "android-devices-table" : ""}`}
          columns={columns}
          data={filteredDevices}
          rowKey={(d) => d.ip}
          onRowClick={(d) => navigate(`/devices/${d.ip}`)}
          rowClassName={(d) => (d.status === "online" ? undefined : "device-row-offline")}
        />
      )}
    </div>
    </PullToRefresh>
  );
}
