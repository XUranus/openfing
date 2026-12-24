import { useEffect, useRef } from "react";
import { useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { useScan } from "../context/ScanContext";
import { Wifi, Monitor, Shield, Activity, AlertCircle, ShieldAlert, Bell, X } from "lucide-react";
import KpiCard from "../components/KpiCard";
import GlassTable from "../components/GlassTable";
import type { Column } from "../components/GlassTable";
import type { Device } from "../types";
import { DeviceTypeIcon, InterfaceTypeIcon } from "../components/icons";
import { useTranslation } from "../i18n";
export default function Dashboard() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const {
    devices,
    interfaces,
    selectedInterface,
    scanning,
    scanMessage,
    error,
    lastScanTime,
    needsElevation,
    notifications,
    requestElevation,
    loadInterfaces,
    setSelectedInterface,
    startScan,
    checkPermissions,
    clearError,
    dismissNotification,
    dismissElevation,
  } = useScan();

  useEffect(() => {
    checkPermissions();
    loadInterfaces();
  }, [checkPermissions, loadInterfaces]);

  // Auto-dismiss notifications after 5 seconds
  const timersRef = useRef<Map<number, ReturnType<typeof setTimeout>>>(new Map());
  useEffect(() => {
    for (const n of notifications) {
      if (!timersRef.current.has(n.id)) {
        const timer = setTimeout(() => {
          dismissNotification(n.id);
          timersRef.current.delete(n.id);
        }, 5000);
        timersRef.current.set(n.id, timer);
      }
    }
    // Clean up timers for removed notifications
    for (const [id, timer] of timersRef.current) {
      if (!notifications.find((n) => n.id === id)) {
        clearTimeout(timer);
        timersRef.current.delete(id);
      }
    }
  }, [notifications, dismissNotification]);

  const onlineDevices = devices.filter((d) => d.status === "online").length;
  const unknownDevices = devices.filter((d) => !d.vendor).length;

  const deviceColumns: Column<Device>[] = [
    { key: "ip", header: t("table.ipAddress"), priority: 1, width: 160, render: (d) => <span className="mono">{d.ip}</span> },
    { key: "hostname", header: t("table.hostname"), priority: 1, render: (d) => d.device_model || d.hostname || "—" },
    { key: "vendor", header: t("table.vendor"), priority: 2, render: (d) => d.vendor || "—" },
    {
      key: "type", header: t("table.type"), priority: 2,
      render: (d) => (
        <span style={{ display: "flex", alignItems: "center", gap: "6px" }}>
          <DeviceTypeIcon type={d.device_type} size={14} />
          <span className="badge">{d.device_type}</span>
        </span>
      ),
    },
    { key: "ports", header: t("table.ports"), priority: 3, width: 70, render: (d) => d.open_ports.length > 0 ? d.open_ports.length : "—" },
    { key: "status", header: t("table.status"), priority: 1, width: 80, render: (d) => <span className={`status ${d.status}`}>{d.status}</span> },
  ];

  return (
    <div className="dashboard">
      <header className="page-header">
        <h2>{t("dashboard.title")}</h2>
        <div className="header-actions">
          {interfaces.length > 0 && (
            <div className="iface-select-wrapper">
              {selectedInterface && (
                <InterfaceTypeIcon ifaceType={selectedInterface.iface_type} size={16} />
              )}
              <select
                className="iface-select"
                value={selectedInterface?.ip ?? ""}
                onChange={(e) => {
                  const iface = interfaces.find((i) => i.ip === e.target.value);
                  setSelectedInterface(iface ?? null);
                }}
              >
                {interfaces.map((iface) => (
                  <option key={iface.ip} value={iface.ip}>
                    {iface.name} ({iface.ip})
                  </option>
                ))}
              </select>
            </div>
          )}
          {scanning && (
            <button
              className="btn btn-secondary"
              onClick={() => { void invoke("cancel_scan").catch(() => {}); }}
            >
              {t("common.cancel")}
            </button>
          )}
          <button
            className="btn btn-primary"
            onClick={startScan}
            disabled={scanning || interfaces.length === 0}
          >
            {scanning ? (
              <>
                <Activity className="spin" size={14} />
                {scanMessage || t("dashboard.scanning")}
              </>
            ) : (
              t("dashboard.scanNetwork")
            )}
          </button>
        </div>
      </header>

      {needsElevation && (
        <div className="permission-banner">
          <ShieldAlert size={18} />
          <div className="permission-info">
            <strong>{t("dashboard.elevationRequired")}</strong>
            <p>{t("dashboard.elevationHint")}</p>
          </div>
          <button className="permission-btn" onClick={requestElevation}>
            {t("dashboard.grantPermission")}
          </button>
          <button className="error-dismiss" onClick={dismissElevation}>×</button>
        </div>
      )}

      {error && (
        <div className="error-banner">
          <AlertCircle size={14} />
          <span>{error}</span>
          <button className="error-dismiss" onClick={clearError}>×</button>
        </div>
      )}

      {notifications.length > 0 && (
        <div className="notification-stack">
          {notifications.slice(-5).map((n) => (
            <div key={n.id} className={`notification-toast notification-${n.type}`}>
              <Bell size={13} />
              <span>{n.message}</span>
              <button className="notification-dismiss" onClick={() => dismissNotification(n.id)}>
                <X size={11} />
              </button>
            </div>
          ))}
        </div>
      )}

      <div className="stats-grid">
        <KpiCard
          icon={<Monitor size={18} />}
          value={devices.length}
          label={t("dashboard.totalDevices")}
          index={0}
        />
        <KpiCard
          icon={<Wifi size={18} />}
          value={onlineDevices}
          label={t("dashboard.online")}
          iconClass="online"
          index={1}
        />
        <KpiCard
          icon={<Shield size={18} />}
          value={unknownDevices}
          label={t("dashboard.unknownDevices")}
          iconClass={unknownDevices > 0 ? "warning" : ""}
          index={2}
        />
        <KpiCard
          icon={<Activity size={18} />}
          value={interfaces.length}
          label={t("dashboard.interfaces")}
          index={3}
        />
      </div>

      {lastScanTime && (
        <div className="scan-info">
          {t("dashboard.lastScan", { time: lastScanTime.toLocaleTimeString() })}
        </div>
      )}

      <div className="recent-devices">
        <h3>{t("dashboard.recentDevices")}</h3>
        {devices.length === 0 ? (
          <p className="empty-state">
            {t("dashboard.noDevices")}
          </p>
        ) : (
          <GlassTable
            columns={deviceColumns}
            data={devices.slice(0, 10)}
            rowKey={(d) => d.ip}
            emptyText={t("dashboard.noDevices")}
            onRowClick={(d) => navigate(`/devices/${d.ip}`)}
          />
        )}
      </div>
    </div>
  );
}
