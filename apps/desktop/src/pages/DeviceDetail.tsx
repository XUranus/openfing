import { useState, useEffect, useRef } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { useScan } from "../context/ScanContext";
import { ArrowLeft, Wifi, Globe, Shield, Cpu, Loader, AlertCircle, Zap } from "lucide-react";
import type { Device } from "../types";
import { useTranslation } from "../i18n";

export default function DeviceDetail() {
  const { t } = useTranslation();
  const { ip } = useParams<{ ip: string }>();
  const navigate = useNavigate();
  const { devices, scanHost } = useScan();
  const [device, setDevice] = useState<Device | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [wolSent, setWolSent] = useState(false);
  const [customPorts, setCustomPorts] = useState("");
  const [customPortResults, setCustomPortResults] = useState<any[]>([]);
  const [scanningPorts, setScanningPorts] = useState(false);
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
      setError(t("deviceDetail.failedScan", { ip: targetIp, error: String(e) }));
    } finally {
      setLoading(false);
    }
  }

  async function handleWakeOnLan() {
    if (!device?.mac) return;
    try {
      await invoke("wake_on_lan", { mac: device.mac });
      setWolSent(true);
      setTimeout(() => setWolSent(false), 3000);
    } catch (e) {
      setError(t("deviceDetail.wolFailed", { error: String(e) }));
    }
  }

  async function handleCustomPortScan() {
    if (!customPorts.trim() || !ip) return;
    const ports = customPorts
      .split(/[,\s]+/)
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => !isNaN(n) && n > 0 && n <= 65535);
    if (ports.length === 0) {
      setError(t("deviceDetail.invalidPorts"));
      return;
    }

    setScanningPorts(true);
    setError(null);
    try {
      const iface = { name: "", ip: "0.0.0.0", netmask: "255.255.255.0", gateway: null, mac: null, is_up: true, is_loopback: false };
      const results = await invoke<any[]>("scan_custom_ports", { interface: iface, ip, ports });
      setCustomPortResults(results);
    } catch (e) {
      setError(t("deviceDetail.portScanFailed", { error: String(e) }));
    } finally {
      setScanningPorts(false);
    }
  }

  async function handleUdpScan() {
    if (!ip) return;
    setScanningPorts(true);
    setError(null);
    try {
      const results = await invoke<any[]>("scan_udp_ports", { ip });
      setCustomPortResults(results);
    } catch (e) {
      setError(t("deviceDetail.udpScanFailed", { error: String(e) }));
    } finally {
      setScanningPorts(false);
    }
  }

  if (loading && !device) {
    return (
      <div className="loading">
        <Loader size={18} className="spin" />
        <span>{t("deviceDetail.scanning", { ip: ip || "" })}</span>
      </div>
    );
  }

  if (error && !device) {
    return (
      <div className="error-state">
        <AlertCircle size={48} />
        <p>{error}</p>
        <button className="btn btn-primary" onClick={() => ip && doScan(ip)}>{t("common.retry")}</button>
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> {t("common.back")}
        </button>
      </div>
    );
  }

  if (!device) {
    return (
      <div className="loading">
        <span>{t("deviceDetail.notFound")}</span>
      </div>
    );
  }

  return (
    <div className="device-detail">
      <header className="page-header">
        <button className="btn btn-back" onClick={() => navigate("/devices")}>
          <ArrowLeft size={16} /> {t("common.back")}
        </button>
        <h2>{device.hostname || device.ip}</h2>
        {loading && <Loader size={16} className="spin" />}
        {device.mac && (
          <button
            className="btn btn-wake"
            onClick={handleWakeOnLan}
            disabled={wolSent}
            title={t("deviceDetail.wakeOnLanTitle", { mac: device.mac })}
          >
            <Zap size={16} />
            {wolSent ? t("deviceDetail.wakeOnLanSent") : t("deviceDetail.wakeOnLan")}
          </button>
        )}
      </header>

      <div className="detail-grid">
        <motion.div
          className="detail-card"
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ delay: 0 }}
        >
          <h3><Wifi size={16} /> {t("deviceDetail.network")}</h3>
          <dl>
            <dt>{t("deviceDetail.ipAddress")}</dt>
            <dd className="mono">{device.ip}</dd>
            <dt>{t("deviceDetail.macAddress")}</dt>
            <dd className="mono">{device.mac || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.hostname")}</dt>
            <dd>{device.hostname || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.status")}</dt>
            <dd><span className={`status ${device.status}`}>{device.status}</span></dd>
            <dt>{t("deviceDetail.latency")}</dt>
            <dd>{device.rtt_ms ? `${device.rtt_ms.toFixed(1)} ms` : t("common.na")}</dd>
          </dl>
        </motion.div>

        <motion.div
          className="detail-card"
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ delay: 0.08 }}
        >
          <h3><Cpu size={16} /> {t("deviceDetail.device")}</h3>
          <dl>
            <dt>{t("deviceDetail.vendor")}</dt>
            <dd>{device.vendor || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.type")}</dt>
            <dd><span className="badge">{device.device_type}</span></dd>
            <dt>{t("deviceDetail.osGuess")}</dt>
            <dd>{device.os_guess || t("common.unknown")}</dd>
            <dt>{t("deviceDetail.gateway")}</dt>
            <dd>{device.is_gateway ? t("common.yes") : t("common.no")}</dd>
          </dl>
        </motion.div>
      </div>

      {device.open_ports.length > 0 && (
        <div className="ports-section">
          <h3><Globe size={16} /> {t("deviceDetail.openPorts", { count: device.open_ports.length })}</h3>
          <table className="port-table">
            <thead>
              <tr>
                <th>{t("table.port")}</th>
                <th>{t("table.protocol")}</th>
                <th>{t("table.state")}</th>
                <th>{t("table.service")}</th>
                <th>{t("table.banner")}</th>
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
          <h3><Shield size={16} /> {t("deviceDetail.services", { count: device.services.length })}</h3>
          <div className="service-list">
            {device.services.map((svc, i) => (
              <motion.div
                key={`${svc.port}-${svc.name}`}
                className="service-item"
                initial={{ opacity: 0, x: -8 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ delay: i * 0.05 }}
              >
                <span className="service-name">{svc.name}</span>
                <span className="mono">{svc.port}/{svc.protocol}</span>
                {svc.version && <span className="service-version">{svc.version}</span>}
              </motion.div>
            ))}
          </div>
        </div>
      )}

      {/* Custom port scan */}
      <div className="custom-port-section">
        <h3><Globe size={16} /> {t("deviceDetail.customPortScan")}</h3>
        <div className="custom-port-controls">
          <input
            type="text"
            value={customPorts}
            onChange={(e) => setCustomPorts(e.target.value)}
            placeholder={t("deviceDetail.portPlaceholder")}
            className="custom-port-input"
          />
          <button
            className="btn-primary"
            onClick={handleCustomPortScan}
            disabled={scanningPorts}
          >
            {scanningPorts ? t("deviceDetail.scanningPorts") : t("deviceDetail.scanTcp")}
          </button>
          <button
            className="btn-secondary"
            onClick={handleUdpScan}
            disabled={scanningPorts}
          >
            {scanningPorts ? t("deviceDetail.scanningPorts") : t("deviceDetail.scanUdp")}
          </button>
        </div>
        {customPortResults.length > 0 && (
          <table className="port-table">
            <thead>
              <tr>
                <th>{t("table.port")}</th>
                <th>{t("table.protocol")}</th>
                <th>{t("table.state")}</th>
                <th>{t("table.service")}</th>
                <th>{t("table.banner")}</th>
              </tr>
            </thead>
            <tbody>
              {customPortResults.map((port) => (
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
        )}
      </div>
    </div>
  );
}
