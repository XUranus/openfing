import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { Search, Filter, Monitor, Smartphone, Tv, Router, Camera, Printer, Gamepad2, Server, HardDrive, HelpCircle } from "lucide-react";

interface Device {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  device_type: string;
  os_guess: string | null;
  open_ports: any[];
  status: string;
  rtt_ms: number | null;
  is_gateway: boolean;
}

function getDeviceIcon(type: string) {
  switch (type) {
    case "router": return <Router size={18} />;
    case "desktop":
    case "laptop": return <Monitor size={18} />;
    case "smartphone":
    case "tablet": return <Smartphone size={18} />;
    case "smarttv": return <Tv size={18} />;
    case "printer": return <Printer size={18} />;
    case "camera": return <Camera size={18} />;
    case "gameconsole": return <Gamepad2 size={18} />;
    case "server": return <Server size={18} />;
    case "iot": return <HardDrive size={18} />;
    default: return <HelpCircle size={18} />;
  }
}

export default function Devices() {
  const navigate = useNavigate();
  const [devices, setDevices] = useState<Device[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [scanning, setScanning] = useState(false);

  async function startScan() {
    setScanning(true);
    try {
      const interfaces = await invoke<any[]>("get_interfaces");
      if (interfaces.length > 0) {
        const results = await invoke<Device[]>("scan_network", {
          interface: interfaces[0],
        });
        setDevices(results);
      }
    } catch (e) {
      console.error("Scan failed:", e);
    } finally {
      setScanning(false);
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
        <h2>Devices</h2>
        <div className="header-actions">
          <div className="search-box">
            <Search size={16} />
            <input
              type="text"
              placeholder="Search devices..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          <button className="btn btn-primary" onClick={startScan} disabled={scanning}>
            {scanning ? "Scanning..." : "Scan"}
          </button>
        </div>
      </header>

      <div className="device-list">
        {filteredDevices.length === 0 ? (
          <div className="empty-state">
            <Monitor size={48} />
            <p>No devices found. Start a network scan to discover devices.</p>
          </div>
        ) : (
          filteredDevices.map((device) => (
            <div
              key={device.ip}
              className="device-card"
              onClick={() => navigate(`/devices/${device.ip}`)}
            >
              <div className="device-icon">{getDeviceIcon(device.device_type)}</div>
              <div className="device-info">
                <div className="device-name">
                  {device.hostname || device.ip}
                  {device.is_gateway && <span className="badge gateway">Gateway</span>}
                </div>
                <div className="device-meta">
                  <span className="mono">{device.ip}</span>
                  {device.mac && <span className="mono">{device.mac}</span>}
                  {device.vendor && <span>{device.vendor}</span>}
                </div>
              </div>
              <div className="device-status">
                <span className={`status ${device.status}`}>{device.status}</span>
                {device.rtt_ms && <span className="rtt">{device.rtt_ms.toFixed(1)}ms</span>}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
