/// Shared types matching the Rust backend model

export type InterfaceType =
  | "wifi"
  | "ethernet"
  | "loopback"
  | "vmware"
  | "virtual_box"
  | "bridge"
  | "tunnel"
  | "cellular"
  | "docker"
  | "wireguard"
  | "unknown";

export interface NetworkInterface {
  name: string;
  ip: string;
  netmask: string;
  gateway: string | null;
  mac: string | null;
  is_up: boolean;
  is_loopback: boolean;
  iface_type: InterfaceType;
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
  status: "online" | "offline" | "unknown";
  rtt_ms: number | null;
  is_gateway: boolean;
  is_local: boolean;
  is_openfing_agent?: boolean;
  agent_id?: string | null;
  agent_version?: string | null;
  device_model: string | null;
  netbios_name?: string | null;
  snmp_sys_descr?: string | null;
  upnp_friendly_name?: string | null;
  upnp_model_name?: string | null;
  upnp_device_type?: string | null;
  http_server?: string | null;
  http_title?: string | null;
  custom_name: string | null;
  notes: string | null;
  first_seen?: number;
  last_seen?: number;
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
  notify_device_offline: boolean;
  notify_device_online: boolean;
  notify_internet_down: boolean;
  db_path: string;
  use_extended_ports: boolean;
  auto_scan_interval_secs: number;
  auto_block_unknown: boolean;
  auto_speed_test_enabled: boolean;
  auto_speed_test_interval_hours: number;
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
  log_level: string;
  api_enabled: boolean;
  api_port: number;
  api_key: string;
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

export interface PrivacyFinding {
  severity: "High" | "Medium" | "Low";
  category: string;
  title: string;
  description: string;
  ip: string | null;
  mac: string | null;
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

export interface OutageRecord {
  down_timestamp: number;
  up_timestamp: number | null;
  duration_secs: number | null;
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
  code?: string;
  params?: Record<string, string>;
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

export interface WifiNetwork {
  ssid: string;
  bssid: string;
  signal_dbm: number;
  channel: number;
  frequency_mhz: number;
  encryption: string;
  is_connected: boolean;
}

export interface ChannelInfo {
  channel: number;
  band: string;
  ap_count: number;
  congestion: string;
}

export interface WifiAnalysis {
  networks: WifiNetwork[];
  channels: ChannelInfo[];
  recommended_2ghz: number;
  recommended_5ghz: number;
  connected_ssid: string | null;
  connected_channel: number | null;
  connected_signal: number | null;
}

export interface AutomationRule {
  id: number;
  name: string;
  enabled: boolean;
  trigger: Trigger;
  condition: Condition;
  action: RuleAction;
  created_at: number;
}

export interface Trigger {
  type: "NewDevice" | "DeviceOffline" | "DeviceOnline" | "PortOpen" | "InternetDown" | "InternetUp" | "LatencyAbove";
  port?: number;
  threshold_ms?: number;
}

export interface Condition {
  type: "Always" | "DeviceTypeIs" | "VendorContains" | "IpInRange" | "NotKnownDevice";
  device_type?: string;
  text?: string;
  start?: string;
  end?: string;
}

export interface RuleAction {
  type: "BlockDevice" | "SendNotification" | "SendWebhook" | "LogEvent";
  message?: string;
  url?: string;
}

export interface DeviceBandwidth {
  ip: string;
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
  rx_mbps: number;
  tx_mbps: number;
}

export interface BandwidthHistoryEntry {
  id: number;
  device_ip: string;
  timestamp: number;
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
}

export interface RouterCheck {
  name: string;
  passed: boolean;
  severity: string;
  description: string;
}

export interface RouterSecurityScore {
  score: number;
  grade: "A" | "B" | "C" | "D" | "F";
  checks: RouterCheck[];
  issue_count: number;
  critical_count: number;
}

export interface NetworkQualityScore {
  score: number;
  grade: "A" | "B" | "C" | "D" | "F";
  latency_score: number;
  jitter_score: number;
  packet_loss_score: number;
  speed_score: number;
  latency_ms: number;
  jitter_ms: number;
  packet_loss_pct: number;
  download_mbps: number;
  upload_mbps: number;
  recommendations: string[];
}

export interface DhcpLeaseInfo {
  ip: string;
  mac: string;
  hostname: string | null;
}
