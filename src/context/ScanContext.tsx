import { createContext, useContext, useState, useEffect, useCallback, useRef, useMemo, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Device, NetworkInterface } from "../types";

/** Send a native browser notification (works in Tauri WebView) */
function sendBrowserNotification(title: string, body: string) {
  if (typeof Notification === "undefined") return;
  if (Notification.permission === "granted") {
    new Notification(title, { body, icon: "/logo.svg" });
  } else if (Notification.permission !== "denied") {
    Notification.requestPermission().then((perm) => {
      if (perm === "granted") {
        new Notification(title, { body, icon: "/logo.svg" });
      }
    });
  }
}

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
  patchDevice: (ip: string, patch: Partial<Device>) => void;
  checkPermissions: () => Promise<void>;
  requestElevation: () => Promise<void>;
  dismissElevation: () => void;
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
  const [autoScanOnStart, setAutoScanOnStart] = useState(false);
  const didAutoScanRef = useRef(false);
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

      if (result.success) {
        setNeedsElevation(false);
        setHasPermission(true);
        setNotifications((prev) => {
          const id = ++notifIdRef.current;
          const message = result.needs_restart
            ? "Permissions granted! Restarting to apply..."
            : "Permissions granted! You can now scan the network.";
          return [...prev, { id, type: "new_device", message, timestamp: new Date() }];
        });

        // Load interfaces after permissions are granted
        let ifaces: NetworkInterface[] | null = null;
        try {
          ifaces = await invoke<NetworkInterface[]>("get_interfaces");
        } catch {
          // ignore
        }
        if (ifaces) {
          setInterfaces(ifaces);
          if (ifaces.length > 0 && !selectedRef.current) {
            setSelectedInterface(ifaces[0]);
          }
        }
      }
    } catch (e) {
      setError(`Elevation failed: ${e instanceof Error ? e.message : String(e)}`);
    }
  }, [setError]);

  const loadInterfaces = useCallback(async () => {
    try {
      const ifaces = await invoke<NetworkInterface[]>("get_interfaces");
      setInterfaces(ifaces);
      if (ifaces.length > 0 && !selectedRef.current) {
        setSelectedInterface(ifaces[0]);
      }
      setError(null);
    } catch {
      // May not have permissions — don't show error,
      // the elevation banner from checkPermissions will guide the user.
      setInterfaces([]);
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

    // Safety timer: force scanning=false after 2 minutes even if everything else hangs
    const safetyTimer = setTimeout(() => {
      setScanning(false);
      setScanMessage(null);
      setError("Scan timed out. The network may be too large or unresponsive.");
    }, 120_000);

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
      } else if (msg.includes("Scan cancelled") || msg.includes("cancelled")) {
        setError(null);
      } else {
        setError(`Scan failed: ${e instanceof Error ? e.message : String(e)}`);
      }
    } finally {
      clearTimeout(safetyTimer);
      clearInterval(progressInterval);
      setScanning(false);
      setScanMessage(null);
    }
  }, [selectedInterface]);

  // Check permissions once when the app starts. Keeping this at provider level
  // (instead of page level) prevents the banner from re-appearing every time
  // the user switches tabs and returns to a scan page.
  useEffect(() => {
    void checkPermissions();
  }, [checkPermissions]);

  // Auto-scan on startup when enabled in settings (run once)
  useEffect(() => {
    invoke<{ auto_scan_on_start: boolean }>("get_settings")
      .then((s) => setAutoScanOnStart(Boolean(s.auto_scan_on_start)))
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (autoScanOnStart && !didAutoScanRef.current && selectedInterface && !scanning) {
      didAutoScanRef.current = true;
      startScan();
    }
  }, [autoScanOnStart, selectedInterface, scanning, startScan]);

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

  const patchDevice = useCallback((ip: string, patch: Partial<Device>) => {
    setDevices((prev) => prev.map((d) => (d.ip === ip ? { ...d, ...patch } : d)));
  }, []);

  const clearError = useCallback(() => setError(null), []);

  const dismissElevation = useCallback(() => setNeedsElevation(false), []);

  const dismissNotification = useCallback((id: number) => {
    setNotifications((prev) => prev.filter((n) => n.id !== id));
  }, []);

  // Load cached devices from the backend so the first screen is not empty
  // after an app restart (monitor/DB already know the network).
  useEffect(() => {
    invoke<Device[]>("get_devices")
      .then((cached) => {
        if (Array.isArray(cached) && cached.length > 0) {
          setDevices(cached);
        }
      })
      .catch(() => {
        /* Command unavailable in tests/browser preview */
      });
  }, []);

  // Request browser notification permission on mount
  useEffect(() => {
    if (typeof Notification !== "undefined" && Notification.permission === "default") {
      Notification.requestPermission();
    }
  }, []);

  // Listen for tray "Scan Devices" menu events
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen("start-scan", () => {
          startScan();
        })
      )
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {
        /* Event API unavailable (e.g. tests/browser preview) */
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [startScan]);

  // Poll for monitor events every 30 seconds
  useEffect(() => {
    const interval = setInterval(async () => {
      try {
        const events = await invoke<MonitorEvent[]>("get_monitor_events");
        // Sync cached monitor state even when there were no new events.
        try {
          const latest = await invoke<Device[]>("get_devices");
          if (Array.isArray(latest) && latest.length > 0) {
            setDevices(latest);
          }
        } catch {
          /* ignore refresh failure */
        }
        if (events.length === 0) return;

        setNotifications((prev) => {
          const updated = [...prev];
          for (const evt of events) {
            const id = ++notifIdRef.current;
            if (evt.NewDevice) {
              const name = evt.NewDevice.hostname || evt.NewDevice.ip;
              updated.push({ id, type: "new_device", message: `New device: ${name}`, timestamp: new Date() });
              sendBrowserNotification("New Device Detected", `${name} joined the network`);
            } else if (evt.DeviceOnline) {
              const name = evt.DeviceOnline.hostname || evt.DeviceOnline.ip;
              updated.push({ id, type: "device_online", message: `${name} is online`, timestamp: new Date() });
              sendBrowserNotification("Device Online", `${name} is back online`);
            } else if (evt.DeviceOffline) {
              const name = evt.DeviceOffline.hostname || evt.DeviceOffline.ip;
              updated.push({ id, type: "device_offline", message: `${name} went offline`, timestamp: new Date() });
              sendBrowserNotification("Device Offline", `${name} went offline`);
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

  const contextValue = useMemo(() => ({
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
    patchDevice,
    checkPermissions,
    requestElevation,
    dismissElevation,
    clearError,
    dismissNotification,
  }), [
    devices, interfaces, selectedInterface, scanning, scanMessage, error,
    lastScanTime, hasPermission, needsElevation, notifications,
    loadInterfaces, setSelectedInterface, startScan, scanHost, patchDevice,
    checkPermissions, requestElevation, dismissElevation, clearError,
    dismissNotification,
  ]);

  return (
    <ScanContext.Provider value={contextValue}>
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
