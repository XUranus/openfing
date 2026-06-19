import { useState, useEffect, useRef } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useScan } from "../context/ScanContext";
import { ArrowLeft, Wifi, Globe, Shield, Cpu, Loader, AlertCircle } from "lucide-react";
import type { Device } from "../types";

export default function DeviceDetail() {
  const { ip } = useParams<{ ip: string }>();
  const navigate = useNavigate();
  const { devices, scanHost } = useScan();
  const [device, setDevice] = useState<Device | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const scannedRef = useRef<string | null>(null);

  useEffect(() => {
    if (!ip) return;
    // Seed from context if available
    const existing = devices.find((d) => d.ip === ip);
    if (existing && !device) {
      setDevice(existing);
    }
    // Deep scan exactly once per IP
    if (scannedRef.current !== ip) {
      scannedRef.current = ip;
      doScan(ip);
    }
  }, [ip]);

  async function doScan(targetIp: string) {
    setLoading(true);
    setError(null);
    try {
      const result = await scanHost(targetIp);
      setDevice(result);
    } catch (e) {
      setError(`Failed to scan ${targetIp}: ${e}`);
    } finally {
      setLoading(false);
    }
  }

  if (loading && !device) {
    return (
      <div className="loading">
        <Loader size={24} className="spin" />
        <span>Scanning {ip}...</span>
      </div>
    );
  }

  if (error && !device) {
    return (
      <div className="error-state">
        <AlertCircle size={48} />
        <p>{error}</p>
        <button className="btn btn-primary" onClick={() => ip && doScan(ip)}>Retry</button>
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> Back
        </button>
      </div>
    );
  }

  if (!device) {
    return (
      <div className="loading">
        <span>Device not found</span>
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
        {loading && <Loader size={16} className="spin" />}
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
