/// Shared types matching the Rust backend model

export interface NetworkInterface {
  name: string;
  ip: string;
  netmask: string;
  gateway: string | null;
  mac: string | null;
  is_up: boolean;
  is_loopback: boolean;
}

export interface Port {
  number: number;
  protocol: string;
  state: string;
  service: string | null;
  banner: string | null;
}

export interface Service {
  name: string;
  port: number;
  protocol: string;
  version: string | null;
  extra_info: string | null;
}

export interface Device {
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
  is_local: boolean;
}

export interface SpeedTestResult {
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  server: string;
}

export interface NetworkInfo {
  interfaces: NetworkInterface[];
  interface_count: number;
}

export interface AppSettings {
  theme: string;
  scan_timeout_ms: number;
  port_scan_concurrency: number;
  auto_scan_on_start: boolean;
  notify_new_devices: boolean;
  db_path: string;
}
