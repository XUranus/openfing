import { createContext, useContext, useState, useEffect, useCallback, useRef, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Device, NetworkInterface } from "../types";

interface MonitorEvent {
  DeviceOnline?: { ip: string; hostname?: string };
  DeviceOffline?: { ip: string; hostname?: string };
  NewDevice?: { ip: string; mac?: string; hostname?: string };
  LatencySpike?: { ip: string; rtt_ms: number };
}

interface PermissionStatus {
  has_permission: boolean;
  needs_elevation: boolean;
}

interface Notification {
  id: number;
  type: "new_device" | "device_online" | "device_offline" | "latency_spike";
  message: string;
  timestamp: Date;
}

interface ScanState {
  devices: Device[];
  interfaces: NetworkInterface[];
  selectedInterface: NetworkInterface | null;
  scanning: boolean;
  scanMessage: string | null;
  error: string | null;
  lastScanTime: Date | null;
  hasPermission: boolean;
  needsElevation: boolean;
  notifications: Notification[];
}

interface ScanContextType extends ScanState {
  loadInterfaces: () => Promise<void>;
  setSelectedInterface: (iface: NetworkInterface | null) => void;
  startScan: () => Promise<void>;
  scanHost: (ip: string) => Promise<Device>;
  checkPermissions: () => Promise<void>;
  requestElevation: () => Promise<void>;
  clearError: () => void;
  dismissNotification: (id: number) => void;
}

const ScanContext = createContext<ScanContextType | null>(null);

export function ScanProvider({ children }: { children: ReactNode }) {
  const [devices, setDevices] = useState<Device[]>([]);
  const [interfaces, setInterfaces] = useState<NetworkInterface[]>([]);
  const [selectedInterface, setSelectedInterface] = useState<NetworkInterface | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanMessage, setScanMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lastScanTime, setLastScanTime] = useState<Date | null>(null);
  const [hasPermission, setHasPermission] = useState(true);
  const [needsElevation, setNeedsElevation] = useState(false);
  const [notifications, setNotifications] = useState<Notification[]>([]);
  const notifIdRef = useRef(0);

  const selectedRef = useRef(selectedInterface);
  selectedRef.current = selectedInterface;

  const checkPermissions = useCallback(async () => {
    try {
      const status = await invoke<PermissionStatus>("check_scan_permissions");
      setHasPermission(status.has_permission);
      setNeedsElevation(status.needs_elevation);
    } catch {
      // If check fails, assume we need elevation
      setNeedsElevation(true);
    }
  }, []);

  const requestElevation = useCallback(async () => {
    try {
      const result = await invoke<{ success: boolean; needs_restart: boolean }>("request_elevation");
      if (result.success && result.needs_restart) {
        setError("Permissions granted! Please restart the app for changes to take effect.");
      } else if (result.success) {
        await checkPermissions();
      } else {
        setError("Elevation was not completed. Please try again.");
      }
    } catch (e) {
      setError(`Elevation failed: ${e}`);
    }
  }, [checkPermissions, setError]);

  const loadInterfaces = useCallback(async () => {
    try {
      const ifaces = await invoke<NetworkInterface[]>("get_interfaces");
      setInterfaces(ifaces);
      if (ifaces.length > 0 && !selectedRef.current) {
        setSelectedInterface(ifaces[0]);
      }
      setError(null);
    } catch (e) {
      setError(`Failed to load interfaces: ${e}`);
    }
  }, []);

  const startScan = useCallback(async () => {
    if (!selectedInterface) {
      setError("No network interface selected");
      return;
    }
    setScanning(true);
    setScanMessage("Initializing scan...");
    setError(null);

    // Poll for progress while scanning
    const progressInterval = setInterval(async () => {
      try {
        const progress = await invoke<{ phase: string; discovered: number; message: string } | null>("get_scan_progress");
        if (progress) {
          setScanMessage(progress.discovered > 0
            ? `${progress.message} (${progress.discovered} found)`
            : progress.message
          );
        }
      } catch { /* ignore polling errors */ }
    }, 500);

    try {
      const results = await invoke<Device[]>("scan_network", {
        interface: selectedInterface,
      });
      setDevices(results);
      setLastScanTime(new Date());
      setHasPermission(true);
    } catch (e) {
      const msg = String(e);
      if (msg.includes("Operation not permitted") || msg.includes("Permission denied")) {
        setHasPermission(false);
        setNeedsElevation(true);
        setError("Scan requires elevated permissions. Click 'Grant Permissions' below.");
      } else {
        setError(`Scan failed: ${e}`);
      }
    } finally {
      clearInterval(progressInterval);
      setScanning(false);
      setScanMessage(null);
    }
  }, [selectedInterface]);

  const scanHost = useCallback(async (ip: string): Promise<Device> => {
    if (!selectedInterface) {
      throw new Error("No network interface selected");
    }
    const device = await invoke<Device>("scan_host", {
      interface: selectedInterface,
      ip,
    });
    setDevices((prev) => {
      const idx = prev.findIndex((d) => d.ip === ip);
      if (idx >= 0) {
        const next = [...prev];
        next[idx] = device;
        return next;
      }
      return [...prev, device];
    });
    return device;
  }, [selectedInterface]);

  const clearError = useCallback(() => setError(null), []);

  const dismissNotification = useCallback((id: number) => {
    setNotifications((prev) => prev.filter((n) => n.id !== id));
  }, []);

  // Poll for monitor events every 30 seconds
  useEffect(() => {
    const interval = setInterval(async () => {
      try {
        const events = await invoke<MonitorEvent[]>("get_monitor_events");
        if (events.length === 0) return;

        setNotifications((prev) => {
          const updated = [...prev];
          for (const evt of events) {
            const id = ++notifIdRef.current;
            if (evt.NewDevice) {
              const name = evt.NewDevice.hostname || evt.NewDevice.ip;
              updated.push({ id, type: "new_device", message: `New device: ${name}`, timestamp: new Date() });
            } else if (evt.DeviceOnline) {
              const name = evt.DeviceOnline.hostname || evt.DeviceOnline.ip;
              updated.push({ id, type: "device_online", message: `${name} is online`, timestamp: new Date() });
            } else if (evt.DeviceOffline) {
              const name = evt.DeviceOffline.hostname || evt.DeviceOffline.ip;
              updated.push({ id, type: "device_offline", message: `${name} went offline`, timestamp: new Date() });
            } else if (evt.LatencySpike) {
              updated.push({ id, type: "latency_spike", message: `${evt.LatencySpike.ip} latency spike: ${evt.LatencySpike.rtt_ms.toFixed(0)}ms`, timestamp: new Date() });
            }
          }
          // Keep only last 20 notifications
          return updated.slice(-20);
        });
      } catch {
        // Silently ignore polling errors
      }
    }, 30000);

    return () => clearInterval(interval);
  }, []);

  return (
    <ScanContext.Provider
      value={{
        devices,
        interfaces,
        selectedInterface,
        scanning,
        scanMessage,
        error,
        lastScanTime,
        hasPermission,
        needsElevation,
        notifications,
        loadInterfaces,
        setSelectedInterface,
        startScan,
        scanHost,
        checkPermissions,
        requestElevation,
        clearError,
        dismissNotification,
      }}
    >
      {children}
    </ScanContext.Provider>
  );
}

export function useScan() {
  const ctx = useContext(ScanContext);
  if (!ctx) {
    throw new Error("useScan must be used within a ScanProvider");
  }
  return ctx;
}
