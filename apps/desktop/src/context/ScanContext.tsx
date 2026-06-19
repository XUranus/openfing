import { createContext, useContext, useState, useCallback, useRef, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Device, NetworkInterface } from "../types";

interface ScanState {
  devices: Device[];
  interfaces: NetworkInterface[];
  selectedInterface: NetworkInterface | null;
  scanning: boolean;
  error: string | null;
  lastScanTime: Date | null;
}

interface ScanContextType extends ScanState {
  loadInterfaces: () => Promise<void>;
  setSelectedInterface: (iface: NetworkInterface | null) => void;
  startScan: () => Promise<void>;
  scanHost: (ip: string) => Promise<Device>;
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

  const selectedRef = useRef(selectedInterface);
  selectedRef.current = selectedInterface;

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
    } catch (e) {
      setError(`Scan failed: ${e}`);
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
    // Update device in the list if it exists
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
        loadInterfaces,
        setSelectedInterface,
        startScan,
        scanHost,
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
