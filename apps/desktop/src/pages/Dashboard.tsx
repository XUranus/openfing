import { useEffect } from "react";
import { useScan } from "../context/ScanContext";
import { Wifi, Monitor, Shield, Activity, AlertCircle, ShieldAlert } from "lucide-react";

export default function Dashboard() {
  const {
    devices,
    interfaces,
    selectedInterface,
    scanning,
    error,
    lastScanTime,
    needsElevation,
    loadInterfaces,
    setSelectedInterface,
    startScan,
    checkPermissions,
    clearError,
  } = useScan();

  useEffect(() => {
    checkPermissions();
    loadInterfaces();
  }, [checkPermissions, loadInterfaces]);

  const onlineDevices = devices.filter((d) => d.status === "online").length;

  return (
    <div className="dashboard">
      <header className="page-header">
        <h2>Dashboard</h2>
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
          <button className="btn btn-primary" onClick={startScan} disabled={scanning || interfaces.length === 0}>
            {scanning ? "Scanning..." : "Scan Network"}
          </button>
        </div>
      </header>

      {/* Permission warning banner */}
      {needsElevation && (
        <div className="permission-banner">
          <ShieldAlert size={20} />
          <div className="permission-info">
            <strong>Elevated permissions required</strong>
            <p>Network scanning needs raw socket access. Run this in your terminal, then restart the app:</p>
            <code className="permission-cmd">{"sudo setcap cap_net_raw,cap_net_admin+ep $(which openfing-desktop 2>/dev/null || echo '/path/to/openfing-desktop')"}</code>
            <p className="permission-hint">Or run the app with: <code>{"sudo -E cargo tauri dev"}</code></p>
          </div>
          <button className="error-dismiss" onClick={() => checkPermissions()}>×</button>
        </div>
      )}

      {error && (
        <div className="error-banner">
          <AlertCircle size={16} />
          <span>{error}</span>
          <button className="error-dismiss" onClick={clearError}>×</button>
        </div>
      )}

      <div className="stats-grid">
        <div className="stat-card">
          <div className="stat-icon">
            <Monitor size={24} />
          </div>
          <div className="stat-info">
            <span className="stat-value">{devices.length}</span>
            <span className="stat-label">Total Devices</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-icon online">
            <Wifi size={24} />
          </div>
          <div className="stat-info">
            <span className="stat-value">{onlineDevices}</span>
            <span className="stat-label">Online</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-icon">
            <Shield size={24} />
          </div>
          <div className="stat-info">
            <span className="stat-value">
              {devices.filter((d) => !d.vendor).length}
            </span>
            <span className="stat-label">Unknown Devices</span>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-icon">
            <Activity size={24} />
          </div>
          <div className="stat-info">
            <span className="stat-value">{interfaces.length}</span>
            <span className="stat-label">Interfaces</span>
          </div>
        </div>
      </div>

      {lastScanTime && (
        <div className="scan-info">
          Last scan: {lastScanTime.toLocaleTimeString()}
        </div>
      )}

      <div className="recent-devices">
        <h3>Recent Devices</h3>
        {devices.length === 0 ? (
          <p className="empty-state">
            No devices found. Click "Scan Network" to discover devices.
          </p>
        ) : (
          <table className="device-table">
            <thead>
              <tr>
                <th>IP Address</th>
                <th>Hostname</th>
                <th>Vendor</th>
                <th>Type</th>
                <th>Ports</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {devices.slice(0, 10).map((device) => (
                <tr key={device.ip}>
                  <td className="mono">{device.ip}</td>
                  <td>{device.hostname || "-"}</td>
                  <td>{device.vendor || "-"}</td>
                  <td>
                    <span className="badge">{device.device_type}</span>
                  </td>
                  <td>{device.open_ports.length > 0 ? device.open_ports.length : "-"}</td>
                  <td>
                    <span className={`status ${device.status}`}>
                      {device.status}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
