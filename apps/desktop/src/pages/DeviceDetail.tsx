import { useState, useEffect } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Wifi, Globe, Shield, Cpu } from "lucide-react";

interface Device {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  device_type: string;
  os_guess: string | null;
  open_ports: Port[];
  services: Service[];
  status: string;
  rtt_ms: number | null;
  is_gateway: boolean;
}

interface Port {
  number: number;
  protocol: string;
  state: string;
  service: string | null;
  banner: string | null;
}

interface Service {
  name: string;
  port: number;
  protocol: string;
  version: string | null;
}

export default function DeviceDetail() {
  const { ip } = useParams<{ ip: string }>();
  const navigate = useNavigate();
  const [device, setDevice] = useState<Device | null>(null);
  const [scanning, setScanning] = useState(false);

  useEffect(() => {
    if (ip) scanDevice(ip);
  }, [ip]);

  async function scanDevice(targetIp: string) {
    setScanning(true);
    try {
      const interfaces = await invoke<any[]>("get_interfaces");
      if (interfaces.length > 0) {
        const result = await invoke<Device>("scan_host", {
          interface: interfaces[0],
          ip: targetIp,
        });
        setDevice(result);
      }
    } catch (e) {
      console.error("Scan failed:", e);
    } finally {
      setScanning(false);
    }
  }

  if (!device) {
    return (
      <div className="loading">
        {scanning ? "Scanning device..." : "Loading..."}
      </div>
    );
  }

  return (
    <div className="device-detail">
      <header className="page-header">
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> Back
        </button>
        <h2>{device.hostname || device.ip}</h2>
      </header>

      <div className="detail-grid">
        <div className="detail-card">
          <h3><Wifi size={16} /> Network</h3>
          <dl>
            <dt>IP Address</dt>
            <dd className="mono">{device.ip}</dd>
            <dt>MAC Address</dt>
            <dd className="mono">{device.mac || "Unknown"}</dd>
            <dt>Hostname</dt>
            <dd>{device.hostname || "Unknown"}</dd>
            <dt>Status</dt>
            <dd><span className={`status ${device.status}`}>{device.status}</span></dd>
            <dt>Latency</dt>
            <dd>{device.rtt_ms ? `${device.rtt_ms.toFixed(1)} ms` : "N/A"}</dd>
          </dl>
        </div>

        <div className="detail-card">
          <h3><Cpu size={16} /> Device</h3>
          <dl>
            <dt>Vendor</dt>
            <dd>{device.vendor || "Unknown"}</dd>
            <dt>Type</dt>
            <dd><span className="badge">{device.device_type}</span></dd>
            <dt>OS Guess</dt>
            <dd>{device.os_guess || "Unknown"}</dd>
            <dt>Gateway</dt>
            <dd>{device.is_gateway ? "Yes" : "No"}</dd>
          </dl>
        </div>
      </div>

      {device.open_ports.length > 0 && (
        <div className="ports-section">
          <h3><Globe size={16} /> Open Ports ({device.open_ports.length})</h3>
          <table className="port-table">
            <thead>
              <tr>
                <th>Port</th>
                <th>Protocol</th>
                <th>State</th>
                <th>Service</th>
                <th>Banner</th>
              </tr>
            </thead>
            <tbody>
              {device.open_ports.map((port) => (
                <tr key={`${port.number}-${port.protocol}`}>
                  <td className="mono">{port.number}</td>
                  <td>{port.protocol}</td>
                  <td><span className={`port-state ${port.state}`}>{port.state}</span></td>
                  <td>{port.service || "-"}</td>
                  <td className="banner">{port.banner || "-"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {device.services.length > 0 && (
        <div className="services-section">
          <h3><Shield size={16} /> Services ({device.services.length})</h3>
          <div className="service-list">
            {device.services.map((svc) => (
              <div key={`${svc.port}-${svc.name}`} className="service-item">
                <span className="service-name">{svc.name}</span>
                <span className="mono">{svc.port}/{svc.protocol}</span>
                {svc.version && <span className="service-version">{svc.version}</span>}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
