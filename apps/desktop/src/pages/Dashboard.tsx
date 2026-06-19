import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Wifi, Monitor, Shield, Activity } from "lucide-react";

interface Device {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  device_type: string;
  status: string;
}

interface NetworkInfo {
  interfaces: any[];
  interface_count: number;
}

export default function Dashboard() {
  const [devices, setDevices] = useState<Device[]>([]);
  const [networkInfo, setNetworkInfo] = useState<NetworkInfo | null>(null);
  const [scanning, setScanning] = useState(false);

  useEffect(() => {
    loadNetworkInfo();
  }, []);

  async function loadNetworkInfo() {
    try {
      const info = await invoke<NetworkInfo>("get_network_info");
      setNetworkInfo(info);
    } catch (e) {
      console.error("Failed to get network info:", e);
    }
  }

  async function startScan() {
    if (!networkInfo?.interfaces?.length) return;
    setScanning(true);
    try {
      const results = await invoke<Device[]>("scan_network", {
        interface: networkInfo.interfaces[0],
      });
      setDevices(results);
    } catch (e) {
      console.error("Scan failed:", e);
    } finally {
      setScanning(false);
    }
  }

  const onlineDevices = devices.filter((d) => d.status === "online").length;

  return (
    <div className="dashboard">
      <header className="page-header">
        <h2>Dashboard</h2>
        <button
          className="btn btn-primary"
          onClick={startScan}
          disabled={scanning}
        >
          {scanning ? "Scanning..." : "Scan Network"}
        </button>
      </header>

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
            <span className="stat-value">
              {networkInfo?.interfaces?.length || 0}
            </span>
            <span className="stat-label">Interfaces</span>
          </div>
        </div>
      </div>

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
