import { createContext, useContext, useState, useCallback, useRef, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Device, NetworkInterface } from "../types";

interface PermissionStatus {
  has_permission: boolean;
  needs_elevation: boolean;
}

interface ScanState {
  devices: Device[];
  interfaces: NetworkInterface[];
  selectedInterface: NetworkInterface | null;
  scanning: boolean;
  error: string | null;
  lastScanTime: Date | null;
  hasPermission: boolean;
  needsElevation: boolean;
}

interface ScanContextType extends ScanState {
  loadInterfaces: () => Promise<void>;
  setSelectedInterface: (iface: NetworkInterface | null) => void;
  startScan: () => Promise<void>;
  scanHost: (ip: string) => Promise<Device>;
  checkPermissions: () => Promise<void>;
  clearError: () => void;
}

const ScanContext = createContext<ScanContextType | null>(null);

export function ScanProvider({ children }: { children: ReactNode }) {
  const [devices, setDevices] = useState<Device[]>([]);
  const [interfaces, setInterfaces] = useState<NetworkInterface[]>([]);
  const [selectedInterface, setSelectedInterface] = useState<NetworkInterface | null>(null);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastScanTime, setLastScanTime] = useState<Date | null>(null);
  const [hasPermission, setHasPermission] = useState(true);
  const [needsElevation, setNeedsElevation] = useState(false);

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
    setError(null);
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
      setScanning(false);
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

  return (
    <ScanContext.Provider
      value={{
        devices,
        interfaces,
        selectedInterface,
        scanning,
        error,
        lastScanTime,
        hasPermission,
        needsElevation,
        loadInterfaces,
        setSelectedInterface,
        startScan,
        scanHost,
        checkPermissions,
        clearError,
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
