import type {
  Device, NetworkInterface, Port, SpeedTestResult, SpeedTestEntry,
  TimelineEvent, PresenceStatus, PresenceEvent, CameraFinding,
  Insight, ScheduleRule, BlockedDevice, IspRecord, NetworkHealthReport,
  AppSettings,
} from '../../types';

// ── Network Interfaces ──────────────────────────────────────

export const mockInterface: NetworkInterface = {
  name: "eth0",
  ip: "192.168.1.50",
  mac: "AA:BB:CC:11:22:33",
  netmask: "255.255.255.0",
  gateway: "192.168.1.1",
  is_up: true,
  is_loopback: false,
  iface_type: "ethernet",
};

export const mockInterfaces: NetworkInterface[] = [
  mockInterface,
  { name: "wlan0", ip: "192.168.1.51", mac: "AA:BB:CC:44:55:66", netmask: "255.255.255.0", gateway: "192.168.1.1", is_up: true, is_loopback: false, iface_type: "wifi" },
];

// ── Devices ─────────────────────────────────────────────────

export const mockPort: Port = { number: 22, protocol: "tcp", state: "open", service: "ssh", banner: "OpenSSH_8.9" };

export const mockDevice: Device = {
  ip: "192.168.1.100",
  mac: "AA:BB:CC:DD:EE:FF",
  hostname: "test-laptop",
  vendor: "Apple Inc.",
  device_type: "laptop",
  os_guess: "macOS",
  status: "online",
  is_gateway: false,
  is_local: false,
  rtt_ms: 2.5,
  open_ports: [mockPort],
  services: [{ name: "ssh", port: 22, protocol: "tcp", version: "OpenSSH_8.9", extra_info: null }],
  device_model: "MacBook Pro (MacBookPro18,3)",
  custom_name: null,
  notes: null,
};

export const mockGateway: Device = {
  ip: "192.168.1.1",
  mac: "11:22:33:44:55:66",
  hostname: "router.local",
  vendor: "TP-Link",
  device_type: "router",
  os_guess: "Linux",
  status: "online",
  is_gateway: true,
  is_local: false,
  rtt_ms: 1.2,
  open_ports: [
    { number: 80, protocol: "tcp", state: "open", service: "http", banner: "lighttpd" },
    { number: 443, protocol: "tcp", state: "open", service: "https", banner: null },
  ],
  services: [],
  device_model: "TP-Link Archer C7",
  custom_name: null,
  notes: null,
};

export const mockOfflineDevice: Device = {
  ip: "192.168.1.101",
  mac: null,
  hostname: "old-phone",
  vendor: null,
  device_type: "unknown",
  os_guess: null,
  status: "offline",
  is_gateway: false,
  is_local: false,
  rtt_ms: null,
  open_ports: [],
  services: [],
  device_model: null,
  custom_name: null,
  notes: null,
};

export const mockDevices: Device[] = [mockGateway, mockDevice, mockOfflineDevice];

// ── Settings ────────────────────────────────────────────────

export const mockSettings: AppSettings = {
  theme: "dark",
  scan_timeout_ms: 3000,
  port_scan_concurrency: 50,
  auto_scan_on_start: false,
  use_extended_ports: false,
  auto_scan_interval_secs: 1800,
  auto_block_unknown: false,
  auto_speed_test_enabled: false,
  auto_speed_test_interval_hours: 6,
  notify_new_devices: true,
  notify_device_offline: true,
  notify_device_online: true,
  notify_internet_down: true,
  email_enabled: false,
  smtp_server: "",
  smtp_port: 587,
  smtp_username: "",
  smtp_password: "",
  email_from: "",
  email_to: "",
  webhook_enabled: false,
  webhook_url: "",
  daily_time_limit_mins: 0,
  log_level: "info",
  db_path: "~/.openfing/openfing.db",
  api_enabled: false,
  api_port: 9821,
  api_key: "",
};

// ── Security ────────────────────────────────────────────────

export const mockSecurityFinding = {
  title: "SSH service exposed",
  description: "OpenSSH 8.9 running on port 22",
  severity: "medium" as const,
  port: 22,
  recommendation: "Disable SSH if not needed, or restrict access with firewall rules.",
};

export const mockRouterVuln = {
  title: "Default credentials",
  description: "Router web interface accessible with default admin password",
  severity: "high" as const,
  recommendation: "Change the default admin password immediately.",
};

export const mockCameraFinding: CameraFinding = {
  ip: "192.168.1.105",
  mac: "AA:BB:CC:DD:EE:01",
  hostname: "camera-01",
  vendor: "Hikvision",
  reasons: ["OUI vendor matches known camera manufacturer", "RTSP port 554 open"],
};

// ── Speed Test ───────────────────────────────────────────────

export const mockSpeedResult: SpeedTestResult = {
  download_mbps: 95.4,
  upload_mbps: 42.1,
  ping_ms: 12.3,
  jitter_ms: 3.2,
  server: "speedtest.example.com",
};

export const mockSpeedEntry: SpeedTestEntry = {
  id: 1,
  timestamp: Math.floor(Date.now() / 1000) - 3600,
  download_mbps: 90.1,
  upload_mbps: 40.5,
  ping_ms: 15.0,
  jitter_ms: 4.1,
  server: "speedtest.example.com",
};

export const mockSpeedHistory: SpeedTestEntry[] = [
  mockSpeedEntry,
  { ...mockSpeedEntry, id: 2, timestamp: mockSpeedEntry.timestamp - 7200, download_mbps: 85.3, upload_mbps: 38.2 },
  { ...mockSpeedEntry, id: 3, timestamp: mockSpeedEntry.timestamp - 14400, download_mbps: 92.7, upload_mbps: 41.0 },
];

// ── DNS Benchmark ────────────────────────────────────────────

export const mockDnsReport = {
  results: [
    { server: "Google", ip: "8.8.8.8", avg_ms: 12.5, min_ms: 10.0, max_ms: 15.0, success_rate: 1.0 },
    { server: "Cloudflare", ip: "1.1.1.1", avg_ms: 8.2, min_ms: 7.0, max_ms: 10.0, success_rate: 1.0 },
    { server: "Quad9", ip: "9.9.9.9", avg_ms: 18.0, min_ms: 15.0, max_ms: 22.0, success_rate: 0.95 },
  ],
  fastest: "Cloudflare",
  query_domain: "example.com",
};

// ── Traceroute ───────────────────────────────────────────────

export const mockTracerouteResult = {
  target: "8.8.8.8",
  hops: [
    { hop: 1, ip: "192.168.1.1", rtt_ms: 1.2, hostname: "router.local" },
    { hop: 2, ip: "10.0.0.1", rtt_ms: 5.4, hostname: null },
    { hop: 3, ip: "8.8.8.8", rtt_ms: 12.1, hostname: "dns.google" },
  ],
  total_ms: 12.1,
};

// ── Health Check ─────────────────────────────────────────────

export const mockHealthReport: NetworkHealthReport = {
  overall_score: 82,
  dns_leak_detected: false,
  dns_latency_ms: 18.5,
  mtu_bytes: 1500,
  packet_loss_pct: 0.5,
  internet_latency_ms: 15.2,
  internet_jitter_ms: 3.1,
  gateway_reachable: true,
  gateway_latency_ms: 1.2,
  recommendations: [
    "Consider updating router firmware",
    "2 devices have been offline for over 24 hours",
  ],
};

// ── Presence ─────────────────────────────────────────────────

export const mockPresenceStatus: PresenceStatus = {
  ip: "192.168.1.100",
  hostname: "test-laptop",
  mac: "AA:BB:CC:DD:EE:FF",
  vendor: "Apple Inc.",
  is_online: true,
  since: Math.floor(Date.now() / 1000) - 3600,
};

export const mockPresenceList: PresenceStatus[] = [
  mockPresenceStatus,
  { ...mockPresenceStatus, ip: "192.168.1.101", hostname: "old-phone", is_online: false, since: null },
  { ...mockPresenceStatus, ip: "192.168.1.1", hostname: "router.local", is_online: true, vendor: "TP-Link" },
];

export const mockPresenceEvent: PresenceEvent = {
  id: 1,
  device_ip: "192.168.1.100",
  mac: "AA:BB:CC:DD:EE:FF",
  hostname: "test-laptop",
  event_type: "online",
  timestamp: Math.floor(Date.now() / 1000) - 300,
};

export const mockPresenceHistory: PresenceEvent[] = [
  mockPresenceEvent,
  { ...mockPresenceEvent, id: 2, event_type: "offline", timestamp: mockPresenceEvent.timestamp - 3600 },
  { ...mockPresenceEvent, id: 3, event_type: "online", timestamp: mockPresenceEvent.timestamp - 7200 },
];

// ── Timeline ─────────────────────────────────────────────────

export const mockTimelineEvent: TimelineEvent = {
  id: 1,
  event_type: "device_online",
  ip: "192.168.1.100",
  detail: "Device came online",
  timestamp: Math.floor(Date.now() / 1000) - 600,
};

export const mockTimelineEvents: TimelineEvent[] = [
  mockTimelineEvent,
  { ...mockTimelineEvent, id: 2, event_type: "new_device", ip: "192.168.1.105", detail: "New device discovered" },
  { ...mockTimelineEvent, id: 3, event_type: "device_offline", ip: "192.168.1.101", detail: "Device went offline" },
  { ...mockTimelineEvent, id: 4, event_type: "latency_spike", ip: "192.168.1.1", detail: "Latency spike: 150ms" },
  { ...mockTimelineEvent, id: 5, event_type: "internet_down", ip: "", detail: "Internet connection lost" },
];

// ── Insights ─────────────────────────────────────────────────

export const mockInsight: Insight = {
  title: "High latency detected",
  description: "Router latency exceeds 100ms",
  severity: "Warning",
  category: "Performance",
  recommendation: "Restart your router or contact your ISP.",
};

export const mockInsights: Insight[] = [
  mockInsight,
  { title: "Unknown device on network", description: "A device without vendor info was detected", severity: "Critical", category: "Security", recommendation: "Verify this device is authorized." },
  { title: "DNS resolution slow", description: "Average DNS response time is above 50ms", severity: "Suggestion", category: "Performance", recommendation: "Consider switching to a faster DNS provider." },
];

// ── Schedule / Parental ──────────────────────────────────────

export const mockScheduleRule: ScheduleRule = {
  id: 1,
  device_ip: "192.168.1.100",
  block_start_hour: 22,
  block_end_hour: 7,
  days_of_week: "Mon,Tue,Wed,Thu,Sun",
  enabled: true,
  created_at: Math.floor(Date.now() / 1000) - 86400,
};

export const mockScheduleRules: ScheduleRule[] = [
  mockScheduleRule,
  { ...mockScheduleRule, id: 2, device_ip: "192.168.1.101", days_of_week: "Fri,Sat" },
];

// ── Blocked Devices ──────────────────────────────────────────

export const mockBlockedDevice: BlockedDevice = {
  ip: "192.168.1.200",
  mac: "FF:EE:DD:CC:BB:AA",
  blocked_at: Math.floor(Date.now() / 1000) - 3600,
  reason: null,
};

export const mockBlockedDevices: BlockedDevice[] = [mockBlockedDevice];

// ── ISP Benchmark ────────────────────────────────────────────

export const mockIspRecord: IspRecord = {
  id: 1,
  timestamp: Math.floor(Date.now() / 1000),
  download_mbps: 95.4,
  upload_mbps: 42.1,
  ping_ms: 12.3,
  jitter_ms: 3.2,
  server: "speedtest.example.com",
  public_ip: "203.0.113.1",
  isp_name: "Example ISP",
};

export const mockIspHistory: IspRecord[] = [
  mockIspRecord,
  { ...mockIspRecord, id: 2, timestamp: mockIspRecord.timestamp - 86400, download_mbps: 88.2 },
];

// ── Scan History ─────────────────────────────────────────────

export const mockScanHistory = [
  { id: 1, timestamp: Math.floor(Date.now() / 1000) - 3600, device_count: 12, duration_ms: 4500 },
  { id: 2, timestamp: Math.floor(Date.now() / 1000) - 7200, device_count: 10, duration_ms: 3800 },
  { id: 3, timestamp: Math.floor(Date.now() / 1000) - 10800, device_count: 11, duration_ms: 4200 },
];

// ── Default mock commands ────────────────────────────────────

export function getDefaultMocks() {
  return {
    get_settings: () => ({ ...mockSettings }),
    save_settings: () => {},
    check_scan_permissions: () => ({ has_permission: true, needs_elevation: false }),
    request_elevation: () => ({ success: true, needs_restart: false }),
    get_interfaces: () => [...mockInterfaces],
    scan_network: () => [...mockDevices],
    get_devices: () => [],
    scan_host: () => ({ ...mockDevice }),
    get_scan_progress: () => null,
    get_monitor_events: () => [],
    get_scan_history: () => [...mockScanHistory],
    get_timeline: () => [...mockTimelineEvents],
    speed_test: () => ({ ...mockSpeedResult }),
    cancel_speed_test: () => true,
    get_speed_history: () => [...mockSpeedHistory],
    traceroute: () => ({ ...mockTracerouteResult }),
    dns_benchmark: () => ({ ...mockDnsReport }),
    network_health_check: () => ({ ...mockHealthReport }),
    get_all_presence: () => [...mockPresenceList],
    get_presence_history: () => [...mockPresenceHistory],
    get_security_findings: () => [["192.168.1.100", [mockSecurityFinding]]],
    get_router_vulns: () => [["192.168.1.1", [mockRouterVuln]]],
    get_camera_findings: () => [mockCameraFinding],
    get_privacy_findings: () => [],
    get_router_security_scores: () => [],
    get_network_insights: () => [...mockInsights],
    get_schedule_rules: () => [...mockScheduleRules],
    add_schedule_rule: () => 3,
    remove_schedule_rule: () => {},
    block_device: () => {},
    unblock_device: () => {},
    get_blocked_devices: () => [...mockBlockedDevices],
    wake_on_lan: () => {},
    scan_custom_ports: () => [mockPort],
    scan_udp_ports: () => [],
    run_isp_benchmark: () => ({ ...mockIspRecord }),
    get_isp_history: () => [...mockIspHistory],
  };
}
