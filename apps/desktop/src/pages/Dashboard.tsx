import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useScan } from "../context/ScanContext";
import { Wifi, Monitor, Shield, Activity, AlertCircle, ShieldAlert, Bell, X } from "lucide-react";
import KpiCard from "../components/KpiCard";
import GlassTable from "../components/GlassTable";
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
  } = useScan();

  useEffect(() => {
    checkPermissions();
    loadInterfaces();
  }, [checkPermissions, loadInterfaces]);

  const onlineDevices = devices.filter((d) => d.status === "online").length;
  const unknownDevices = devices.filter((d) => !d.vendor).length;

  return (
    <div className="dashboard">
      <header className="page-header">
        <h2>{t("dashboard.title")}</h2>
        <div className="header-actions">
          {interfaces.length > 0 && (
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
          <button className="error-dismiss" onClick={() => checkPermissions()}>×</button>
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
          <GlassTable headers={[t("table.ipAddress"), t("table.hostname"), t("table.vendor"), t("table.type"), t("table.ports"), t("table.status")]}>
            {devices.slice(0, 10).map((device) => (
              <tr
                key={device.ip}
                style={{ cursor: "pointer" }}
                onClick={() => navigate(`/devices/${device.ip}`)}
              >
                <td className="mono">{device.ip}</td>
                <td>{device.hostname || "—"}</td>
                <td>{device.vendor || "—"}</td>
                <td>
                  <span className="badge">{device.device_type}</span>
                </td>
                <td>{device.open_ports.length > 0 ? device.open_ports.length : "—"}</td>
                <td>
                  <span className={`status ${device.status}`}>
                    {device.status}
                  </span>
                </td>
              </tr>
            ))}
          </GlassTable>
        )}
      </div>
    </div>
  );
}
