import { useEffect, useRef } from "react";
import { useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { useScan } from "../context/ScanContext";
import { Wifi, Monitor, Shield, Activity, AlertCircle, Bell, X } from "lucide-react";
import KpiCard from "../components/KpiCard";
import GlassTable from "../components/GlassTable";
import { InterfaceTypeIcon } from "../components/icons";
import { useTranslation } from "../i18n";
import AdaptiveSelect from "../components/AdaptiveSelect";
import PullToRefresh from "../components/PullToRefresh";
import { useDeviceColumns } from "../components/deviceColumns";
import ElevationBanner from "../components/ElevationBanner";
import { isAndroid } from "../utils/platform";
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
    notifications,
    loadInterfaces,
    setSelectedInterface,
    startScan,
    clearError,
    dismissNotification,
  } = useScan();

  useEffect(() => {
    loadInterfaces();
  }, [loadInterfaces]);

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

  const deviceColumns = useDeviceColumns(isAndroid, selectedInterface?.netmask);

  return (
    <PullToRefresh onRefresh={() => (scanning ? Promise.resolve() : startScan())}>
    <div className="dashboard">
      <header className="page-header">
        <h2>{t("dashboard.title")}</h2>
        <div className={`header-actions ${isAndroid ? "dashboard-actions-mobile" : ""}`}>
          {interfaces.length > 0 && (
            <div className="iface-select-wrapper">
              {selectedInterface && (
                <InterfaceTypeIcon ifaceType={selectedInterface.iface_type} size={16} />
              )}
              <AdaptiveSelect
                className="iface-select"
                value={selectedInterface?.ip ?? ""}
                onChange={(val) => {
                  const iface = interfaces.find((i) => i.ip === val);
                  setSelectedInterface(iface ?? null);
                }}
                options={interfaces.map((iface) => ({
                  value: iface.ip,
                  label: `${iface.name} (${iface.ip})`,
                }))}
              />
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

      <ElevationBanner />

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
            className={`devices-table ${isAndroid ? "android-devices-table" : ""}`}
            columns={deviceColumns}
            data={devices.slice(0, 10)}
            rowKey={(d) => d.ip}
            emptyText={t("dashboard.noDevices")}
            onRowClick={(d) => navigate(`/devices/${d.ip}`)}
            rowClassName={(d) => (d.status === "online" ? undefined : "device-row-offline")}
          />
        )}
      </div>
    </div>
    </PullToRefresh>
  );
}
