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
  public_ip: string | null;
  dns_servers: string[];
  ssid: string | null;
}

export interface AppSettings {
  theme: string;
  scan_timeout_ms: number;
  port_scan_concurrency: number;
  auto_scan_on_start: boolean;
  notify_new_devices: boolean;
  db_path: string;
  use_extended_ports: boolean;
  auto_scan_interval_secs: number;
  auto_block_unknown: boolean;
  email_enabled: boolean;
  smtp_server: string;
  smtp_port: number;
  smtp_username: string;
  smtp_password: string;
  email_from: string;
  email_to: string;
  webhook_enabled: boolean;
  webhook_url: string;
  daily_time_limit_mins: number;
}

export interface SecurityFinding {
  severity: string;
  title: string;
  description: string;
  port: number | null;
  recommendation: string;
}

export interface RouterVulnFinding {
  severity: string;
  title: string;
  description: string;
  recommendation: string;
}

// ── New feature types ────────────────────────────────────

export interface TimelineEvent {
  id: number;
  timestamp: number;
  event_type: string;
  ip: string | null;
  detail: string | null;
}

export interface CameraFinding {
  ip: string;
  mac: string | null;
  vendor: string | null;
  hostname: string | null;
  reasons: string[];
}

export interface SpeedTestEntry {
  id: number;
  timestamp: number;
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  server: string | null;
}

export interface PresenceEvent {
  id: number;
  device_ip: string;
  mac: string | null;
  hostname: string | null;
  event_type: string;
  timestamp: number;
}

export interface PresenceStatus {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  is_online: boolean;
  since: number | null;
}

export interface BlockedDevice {
  ip: string;
  mac: string | null;
  blocked_at: number;
  reason: string | null;
}

export interface ScheduleRule {
  id: number;
  device_ip: string;
  block_start_hour: number;
  block_end_hour: number;
  days_of_week: string;
  enabled: boolean;
  created_at: number;
}

export interface IspRecord {
  id: number;
  timestamp: number;
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  public_ip: string | null;
  isp_name: string | null;
  server: string | null;
}

export interface BandwidthSample {
  interface: string;
  rx_bytes: number;
  tx_bytes: number;
  rx_packets: number;
  tx_packets: number;
  timestamp: number;
}

export interface NetworkHealthReport {
  overall_score: number;
  dns_leak_detected: boolean;
  dns_latency_ms: number;
  mtu_bytes: number | null;
  packet_loss_pct: number;
  internet_latency_ms: number;
  internet_jitter_ms: number;
  gateway_reachable: boolean;
  gateway_latency_ms: number | null;
  recommendations: string[];
}

export interface Insight {
  category: string;
  severity: string;
  title: string;
  description: string;
  recommendation: string;
}

export interface IspRating {
  download_rating: string;
  upload_rating: string;
  ping_rating: string;
  overall_grade: string;
  download_vs_baseline: number;
  upload_vs_baseline: number;
  ping_vs_baseline: number;
  baseline_region: string;
}

export interface NetworkResult {
  interface: NetworkInterface;
  devices: Device[];
  last_scan: number;
}
