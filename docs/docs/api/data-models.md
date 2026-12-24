---
sidebar_position: 3
title: Data Models
description: Complete reference for all TypeScript and Rust data types used across the OpenFing project.
---

# Data Models

This reference covers every data type used in the OpenFing project. Rust structs and enums are defined in `openfing-core` and the Tauri backend. TypeScript interfaces in the desktop frontend mirror these types with simpler representations (enums become strings, `SystemTime` becomes `number`).

## Device Types

### Device

The primary model representing a discovered network device.

**Rust** (`crates/openfing-core/src/model/device.rs`):

```rust
pub struct Device {
    pub ip: IpAddr,
    pub mac: Option<MacAddress>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub device_type: DeviceType,
    pub os_guess: Option<String>,
    pub open_ports: Vec<Port>,
    pub services: Vec<Service>,
    pub status: DeviceStatus,
    pub first_seen: SystemTime,
    pub last_seen: SystemTime,
    pub rtt_ms: Option<f64>,
    pub is_gateway: bool,
    pub is_local: bool,

    // Extended probe data
    pub netbios_name: Option<String>,
    pub snmp_sys_descr: Option<String>,
    pub upnp_friendly_name: Option<String>,
    pub upnp_model_name: Option<String>,
    pub upnp_device_type: Option<String>,
    pub http_server: Option<String>,
    pub http_title: Option<String>,
    pub device_model: Option<String>,

    // User-editable fields (never overwritten by scans)
    pub custom_name: Option<String>,
    pub notes: Option<String>,
}
```

**TypeScript** (`src/types.ts`):

```typescript
interface Device {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  device_type: string;
  os_guess: string | null;
  open_ports: Port[];
  services: Service[];
  status: "online" | "offline" | "unknown" | string;
  first_seen: number;
  last_seen: number;
  rtt_ms: number | null;
  is_gateway: boolean;
  is_local: boolean;
  netbios_name: string | null;
  snmp_sys_descr: string | null;
  upnp_friendly_name: string | null;
  upnp_model_name: string | null;
  upnp_device_type: string | null;
  http_server: string | null;
  http_title: string | null;
  device_model: string | null;
  custom_name: string | null;
  notes: string | null;
}
```

| Field | Type | Description |
|-------|------|-------------|
| `ip` | `IpAddr` / `string` | IPv4 address of the device |
| `mac` | `Option<MacAddress>` / `string?` | Hardware MAC address, normalized to uppercase colon-separated format |
| `hostname` | `Option<String>` / `string?` | Device hostname from DNS, mDNS, or NetBIOS |
| `vendor` | `Option<String>` / `string?` | Manufacturer name from OUI database lookup |
| `device_type` | `DeviceType` / `string` | Auto-classified device type (see DeviceType enum) |
| `os_guess` | `Option<String>` / `string?` | Operating system estimate from TTL and banners |
| `open_ports` | `Vec<Port>` / `Port[]` | Discovered open ports |
| `services` | `Vec<Service>` / `Service[]` | Identified network services |
| `status` | `DeviceStatus` / `string` | Current reachability status (see DeviceStatus enum) |
| `first_seen` | `SystemTime` / `number` | Unix timestamp when the device was first discovered |
| `last_seen` | `SystemTime` / `number` | Unix timestamp of the most recent detection |
| `rtt_ms` | `Option<f64>` / `number?` | Round-trip latency in milliseconds |
| `is_gateway` | `bool` / `boolean` | Whether this device is the network gateway/router |
| `is_local` | `bool` / `boolean` | Whether this is the local machine running OpenFing |
| `netbios_name` | `Option<String>` | NetBIOS name from UDP 137 |
| `snmp_sys_descr` | `Option<String>` | SNMP sysDescr string |
| `upnp_friendly_name` / `upnp_model_name` / `upnp_device_type` | `Option<String>` | UPnP description fields |
| `http_server` / `http_title` | `Option<String>` | HTTP probe Server header and HTML title |
| `device_model` | `Option<String>` | Model from mDNS/UPnP/HTTP/TLS hints |
| `custom_name` / `notes` | `Option<String>` | User-editable fields preserved by scan merge |

### DeviceType

Classification of a discovered device based on fingerprinting.

**Rust**:
```rust
pub enum DeviceType {
    Router,
    Desktop,
    Laptop,
    Smartphone,
    Tablet,
    SmartTV,
    Printer,
    IoT,
    Camera,
    GameConsole,
    Server,
    NetworkDevice,
    Unknown,
}
```

| Value | Description |
|-------|-------------|
| `Router` | Network gateway / wireless router |
| `Desktop` | Desktop computer |
| `Laptop` | Laptop computer |
| `Smartphone` | Mobile phone |
| `Tablet` | Tablet device |
| `SmartTV` | Smart television |
| `Printer` | Network printer |
| `IoT` | Internet of Things device |
| `Camera` | IP camera |
| `GameConsole` | Gaming console |
| `Server` | Server machine |
| `NetworkDevice` | Other network equipment (switch, access point, etc.) |
| `Unknown` | Could not be classified |

### DeviceStatus

Reachability status of a device.

**Rust**:
```rust
pub enum DeviceStatus {
    Online,
    Offline,
    Unknown,
}
```

**TypeScript**: `#[serde(rename_all = "snake_case")]` → `"online"`, `"offline"`, or `"unknown"`.

### MacAddress

A newtype wrapper around `String` that normalizes MAC addresses to uppercase colon-separated format (e.g., `AA:BB:CC:DD:EE:FF`). Provides an `oui()` method to extract the first 3 octets for vendor lookup.

## Port & Service Types

### Port

```rust
pub struct Port {
    pub number: u16,
    pub protocol: Protocol,
    pub state: PortState,
    pub service: Option<String>,
    pub banner: Option<String>,
}
```

```typescript
interface Port {
  number: number;
  protocol: string;
  state: string;
  service: string | null;
  banner: string | null;
}
```

| Field | Type | Description |
|-------|------|-------------|
| `number` | `u16` / `number` | Port number (1-65535) |
| `protocol` | `Protocol` / `string` | IP protocol (see Protocol enum) |
| `state` | `PortState` / `string` | Port scan result (see PortState enum) |
| `service` | `Option<String>` / `string?` | Service name (e.g., "HTTP", "SSH") |
| `banner` | `Option<String>` / `string?` | Service banner grabbed during scan |

### Protocol

```rust
pub enum Protocol {
    TCP,
    UDP,
}
```

### PortState

```rust
pub enum PortState {
    Open,
    Closed,
    Filtered,
    OpenFiltered,
}
```

| Value | Description |
|-------|-------------|
| `Open` | Port is accepting connections |
| `Closed` | Port is reachable but not accepting connections |
| `Filtered` | Port is blocked by a firewall or filter |
| `OpenFiltered` | Cannot determine if open or filtered (common for UDP) |

### Service

A network service identified on a device.

```rust
pub struct Service {
    pub name: String,
    pub port: u16,
    pub protocol: Protocol,
    pub version: Option<String>,
    pub extra_info: Option<String>,
}
```

```typescript
interface Service {
  name: string;
  port: number;
  protocol: string;
  version: string | null;
  extra_info: string | null;
}
```

## Network Types

### NetworkInterface

```rust
pub struct NetworkInterface {
    pub name: String,
    pub ip: IpAddr,
    pub netmask: IpAddr,
    pub gateway: Option<IpAddr>,
    pub mac: Option<String>,
    pub is_up: bool,
    pub is_loopback: bool,
}
```

```typescript
interface NetworkInterface {
  name: string;
  ip: string;
  netmask: string;
  gateway: string | null;
  mac: string | null;
  is_up: boolean;
  is_loopback: boolean;
}
```

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` / `string` | Interface name (e.g., `eth0`, `wlan0`, `en0`) |
| `ip` | `IpAddr` / `string` | Assigned IPv4 address |
| `netmask` | `IpAddr` / `string` | Subnet mask |
| `gateway` | `Option<IpAddr>` / `string?` | Default gateway IP address |
| `mac` | `Option<String>` / `string?` | Hardware MAC address |
| `is_up` | `bool` / `boolean` | Whether the interface is active |
| `is_loopback` | `bool` / `boolean` | Whether this is the loopback interface (`127.0.0.1`) |

Rust methods: `network_address()`, `cidr_prefix()`, `host_count()`.

### NetworkInfo

Complete network information snapshot.

```rust
pub struct NetworkInfo {
    pub interfaces: Vec<NetworkInterface>,
    pub interface_count: usize,
    pub public_ip: Option<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
    pub ssid: Option<String>,
}
```

```typescript
interface NetworkInfo {
  interfaces: NetworkInterface[];
  interface_count: number;
  public_ip: string | null;
  dns_servers: string[];
  ssid: string | null;
}
```

### NetworkResult

Per-network scan results (for multi-network support).

```rust
pub struct NetworkResult {
    pub interface: NetworkInterface,
    pub devices: Vec<Device>,
    pub last_scan: u64,
}
```

```typescript
interface NetworkResult {
  interface: NetworkInterface;
  devices: Device[];
  last_scan: number;
}
```

### LatencyMeasurement

```rust
pub struct LatencyMeasurement {
    pub host: IpAddr,
    pub rtt_ms: f64,
    pub packet_loss: f64,
    pub jitter_ms: f64,
    pub samples: u32,
}
```

## Security Types

### RiskLevel

```rust
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}
```

### SecurityFinding

```rust
pub struct SecurityFinding {
    pub severity: RiskLevel,
    pub title: String,
    pub description: String,
    pub port: Option<u16>,
    pub recommendation: String,
}
```

```typescript
interface SecurityFinding {
  severity: string;
  title: string;
  description: string;
  port: number | null;
  recommendation: string;
}
```

### RouterVulnFinding

```rust
pub struct RouterVulnFinding {
    pub severity: RiskLevel,
    pub title: String,
    pub description: String,
    pub recommendation: String,
}
```

```typescript
interface RouterVulnFinding {
  severity: string;
  title: string;
  description: string;
  recommendation: string;
}
```

### CameraFinding

```rust
pub struct CameraFinding {
    pub ip: IpAddr,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub hostname: Option<String>,
    pub reasons: Vec<String>,
}
```

```typescript
interface CameraFinding {
  ip: string;
  mac: string | null;
  vendor: string | null;
  hostname: string | null;
  reasons: string[];
}
```

## Event Types

### TimelineEvent

```rust
pub struct TimelineEvent {
    pub id: i64,
    pub timestamp: u64,
    pub event_type: String,
    pub ip: Option<String>,
    pub detail: Option<String>,
}
```

```typescript
interface TimelineEvent {
  id: number;
  timestamp: number;
  event_type: string;
  ip: string | null;
  detail: string | null;
}
```

### MonitorEvent

Network monitoring events generated by the background monitor.

```rust
pub enum MonitorEvent {
    DeviceOnline { ip: IpAddr, hostname: Option<String>, timestamp: u64 },
    DeviceOffline { ip: IpAddr, hostname: Option<String>, timestamp: u64 },
    NewDevice { ip: IpAddr, mac: Option<String>, hostname: Option<String>, timestamp: u64 },
    LatencySpike { ip: IpAddr, rtt_ms: f64, timestamp: u64 },
    InternetDown { timestamp: u64 },
    InternetUp { timestamp: u64 },
}
```

| Variant | Fields | Description |
|---------|--------|-------------|
| `DeviceOnline` | `ip`, `hostname`, `timestamp` | A known device came online |
| `DeviceOffline` | `ip`, `hostname`, `timestamp` | A known device went offline |
| `NewDevice` | `ip`, `mac`, `hostname`, `timestamp` | A previously unknown device appeared |
| `LatencySpike` | `ip`, `rtt_ms`, `timestamp` | Abnormally high latency detected |
| `InternetDown` | `timestamp` | Internet connectivity lost |
| `InternetUp` | `timestamp` | Internet connectivity restored |

### PresenceEvent

```rust
pub struct PresenceEvent {
    pub id: i64,
    pub device_ip: String,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub event_type: String,
    pub timestamp: u64,
}
```

```typescript
interface PresenceEvent {
  id: number;
  device_ip: string;
  mac: string | null;
  hostname: string | null;
  event_type: string;
  timestamp: number;
}
```

### PresenceStatusEntry

Current presence status for a device.

```rust
pub struct PresenceStatusEntry {
    pub ip: IpAddr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub is_online: bool,
    pub since: Option<u64>,
}
```

```typescript
interface PresenceStatus {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  is_online: boolean;
  since: number | null;
}
```

## Speed & Diagnostics Types

### SpeedTestResult

```rust
pub struct SpeedTestResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub server: String,
}
```

```typescript
interface SpeedTestResult {
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  server: string;
}
```

### SpeedTestEntry

Persisted speed test record from the database.

```rust
pub struct SpeedTestEntry {
    pub id: i64,
    pub timestamp: u64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub server: Option<String>,
}
```

```typescript
interface SpeedTestEntry {
  id: number;
  timestamp: number;
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  server: string | null;
}
```

### NetworkHealthReport

```rust
pub struct NetworkHealthReport {
    pub overall_score: u32,        // 0-100
    pub dns_leak_detected: bool,
    pub dns_latency_ms: f64,
    pub mtu_bytes: Option<u32>,
    pub packet_loss_pct: f64,
    pub internet_latency_ms: f64,
    pub internet_jitter_ms: f64,
    pub gateway_reachable: bool,
    pub gateway_latency_ms: Option<f64>,
    pub recommendations: Vec<String>,
}
```

```typescript
interface NetworkHealthReport {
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
```

### DnsBenchmarkResult

```rust
pub struct DnsBenchmarkResult {
    pub server: String,
    pub ip: IpAddr,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub success_rate: f64,
}
```

### DnsBenchmarkReport

```rust
pub struct DnsBenchmarkReport {
    pub results: Vec<DnsBenchmarkResult>,
    pub fastest: String,
    pub query_domain: String,
}
```

### TracerouteHop

```rust
pub struct TracerouteHop {
    pub hop: u8,
    pub ip: Option<IpAddr>,
    pub rtt_ms: Option<f64>,
    pub hostname: Option<String>,
}
```

### TracerouteResult

```rust
pub struct TracerouteResult {
    pub target: IpAddr,
    pub hops: Vec<TracerouteHop>,
    pub total_ms: f64,
}
```

## ISP Benchmark Types

### IspRecord

```rust
pub struct IspRecord {
    pub id: i64,
    pub timestamp: u64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub public_ip: Option<String>,
    pub isp_name: Option<String>,
    pub server: Option<String>,
}
```

```typescript
interface IspRecord {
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
```

### IspRating

```rust
pub struct IspRating {
    pub download_rating: IspGrade,
    pub upload_rating: IspGrade,
    pub ping_rating: IspGrade,
    pub overall_grade: IspGrade,
    pub download_vs_baseline: f64,
    pub upload_vs_baseline: f64,
    pub ping_vs_baseline: f64,
    pub baseline_region: String,
}
```

```typescript
interface IspRating {
  download_rating: string;
  upload_rating: string;
  ping_rating: string;
  overall_grade: string;
  download_vs_baseline: number;
  upload_vs_baseline: number;
  ping_vs_baseline: number;
  baseline_region: string;
}
```

### IspGrade

```rust
pub enum IspGrade {
    Excellent,
    Good,
    Average,
    Below,
    Poor,
}
```

## Insights Types

### Insight

```rust
pub struct Insight {
    pub category: InsightCategory,
    pub severity: InsightSeverity,
    /// Stable identifier for client-side localization (e.g. "high_latency_devices").
    pub code: String,
    /// Interpolation parameters for localized title/description/recommendation.
    pub params: HashMap<String, String>,
    /// English fallback copy.
    pub title: String,
    pub description: String,
    pub recommendation: String,
}
```

```typescript
interface Insight {
  category: string;
  severity: string;
  code?: string;
  params?: Record<string, string>;
  title: string;
  description: string;
  recommendation: string;
}
```

### InsightCategory

```rust
pub enum InsightCategory {
    Security,
    Performance,
    Reliability,
    Optimization,
}
```

### InsightSeverity

```rust
pub enum InsightSeverity {
    Info,
    Suggestion,
    Warning,
    Critical,
}
```

## Bandwidth Types

### BandwidthSample

```rust
pub struct BandwidthSample {
    pub interface: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub timestamp: u64,
}
```

```typescript
interface BandwidthSample {
  interface: string;
  rx_bytes: number;
  tx_bytes: number;
  rx_packets: number;
  tx_packets: number;
  timestamp: number;
}
```

### BandwidthRate

```rust
pub struct BandwidthRate {
    pub interface: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
}
```

## Blocking & Scheduling Types

### BlockedDevice

```rust
pub struct BlockedDevice {
    pub ip: String,
    pub mac: Option<String>,
    pub blocked_at: u64,
    pub reason: Option<String>,
}
```

```typescript
interface BlockedDevice {
  ip: string;
  mac: string | null;
  blocked_at: number;
  reason: string | null;
}
```

### ScheduleRule

Parental control schedule for blocking devices during specific hours.

```rust
pub struct ScheduleRule {
    pub id: i64,
    pub device_ip: String,
    pub block_start_hour: i32,
    pub block_end_hour: i32,
    pub days_of_week: String,
    pub enabled: bool,
    pub created_at: u64,
}
```

```typescript
interface ScheduleRule {
  id: number;
  device_ip: string;
  block_start_hour: number;
  block_end_hour: number;
  days_of_week: string;
  enabled: boolean;
  created_at: number;
}
```

| Field | Type | Description |
|-------|------|-------------|
| `id` | `i64` / `number` | Unique rule identifier |
| `device_ip` | `String` / `string` | IP address of the device to block |
| `block_start_hour` | `i32` / `number` | Hour to start blocking (0-23) |
| `block_end_hour` | `i32` / `number` | Hour to stop blocking (0-23). Wraps past midnight if less than start. |
| `days_of_week` | `String` / `string` | Comma-separated days (e.g., `"Mon,Tue,Wed,Thu,Fri"`) |
| `enabled` | `bool` / `boolean` | Whether the rule is active |
| `created_at` | `u64` / `number` | Unix timestamp when the rule was created |

## Scanner Configuration Types

### ScanConfig

```rust
pub struct ScanConfig {
    pub scan_timeout_ms: u64,
    pub port_scan_concurrency: usize,
    pub use_extended_ports: bool,
}
```

### ScanProgress

```rust
pub struct ScanProgress {
    pub phase: String,
    pub discovered: usize,
    pub message: String,
}
```

### ScanHistoryEntry

```rust
pub struct ScanHistoryEntry {
    pub id: i64,
    pub timestamp: u64,
    pub device_count: usize,
    pub duration_ms: u64,
}
```

## Application Settings

### AppSettings

```rust
pub struct AppSettings {
    pub theme: String,
    pub scan_timeout_ms: u64,
    pub port_scan_concurrency: usize,
    pub auto_scan_on_start: bool,
    pub notify_new_devices: bool,
    pub notify_device_offline: bool,
    pub notify_device_online: bool,
    pub notify_internet_down: bool,
    pub db_path: String,
    pub use_extended_ports: bool,
    pub auto_scan_interval_secs: u64,
    pub auto_block_unknown: bool,
    pub email_enabled: bool,
    pub smtp_server: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub email_from: String,
    pub email_to: String,
    pub webhook_enabled: bool,
    pub webhook_url: String,
    pub daily_time_limit_mins: u32,
    pub log_level: String,
    pub api_enabled: bool,
    pub api_port: u16,
    pub api_key: String,
    pub auto_speed_test_enabled: bool,
    pub auto_speed_test_interval_hours: u64,
}
```

```typescript
interface AppSettings {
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
  auto_speed_test_enabled: boolean;
  auto_speed_test_interval_hours: number;
}
```

### PermissionStatus

```rust
pub struct PermissionStatus {
    pub has_permission: bool,
    pub needs_elevation: bool,
}
```

### ElevationResult

```rust
pub struct ElevationResult {
    pub success: bool,
    pub needs_restart: bool,
}
```

## Database Schema

The SQLite database (default: `<app_config_dir>/openfing.db`, e.g. `~/.config/com.openfing.desktop/openfing.db`) contains 12 tables: `devices`, `ports`, `scan_history`, `events`, `speed_tests`, `presence_events`, `blocked_devices`, `schedule_rules`, `isp_records`, `automation_rules`, `daily_usage`, `bandwidth_samples`. Probe columns (`netbios_name`, `snmp_sys_descr`, `upnp_*`, `http_*`, `device_model`, `custom_name`, `notes`) are added to `devices` via automatic migration.

### devices

| Column | Type | Constraints | Description |
|--------|------|-------------|-------------|
| `id` | `INTEGER` | PRIMARY KEY | Auto-increment ID |
| `ip` | `TEXT` | UNIQUE | IPv4 address |
| `mac` | `TEXT` | | MAC address |
| `hostname` | `TEXT` | | Device hostname |
| `vendor` | `TEXT` | | OUI vendor name |
| `device_type` | `TEXT` | | DeviceType enum value |
| `os_guess` | `TEXT` | | OS estimate |
| `status` | `TEXT` | | DeviceStatus enum value |
| `first_seen` | `INTEGER` | | Unix timestamp |
| `last_seen` | `INTEGER` | INDEX | Unix timestamp |
| `rtt_ms` | `REAL` | | Round-trip latency |
| `is_gateway` | `INTEGER` | | Boolean (0/1) |
| `is_local` | `INTEGER` | | Boolean (0/1) |

### ports

| Column | Type | Constraints | Description |
|--------|------|-------------|-------------|
| `id` | `INTEGER` | PRIMARY KEY | Auto-increment ID |
| `device_id` | `INTEGER` | FOREIGN KEY -> devices.id | Parent device |
| `number` | `INTEGER` | | Port number |
| `protocol` | `TEXT` | | "TCP" or "UDP" |
| `state` | `TEXT` | | PortState enum value |
| `service` | `TEXT` | | Service name |
| `banner` | `TEXT` | | Service banner |

Unique constraint: `(device_id, number, protocol)`

### scan_history

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `timestamp` | `INTEGER` | Unix timestamp |
| `device_count` | `INTEGER` | Number of devices found |
| `duration_ms` | `INTEGER` | Scan duration in milliseconds |

### events

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `timestamp` | `INTEGER` | Unix timestamp |
| `event_type` | `TEXT` | Event type string |
| `ip` | `TEXT` | Related device IP (nullable) |
| `detail` | `TEXT` | Event description (nullable) |

### speed_tests

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `timestamp` | `INTEGER` | Unix timestamp |
| `download_mbps` | `REAL` | Download speed in Mbps |
| `upload_mbps` | `REAL` | Upload speed in Mbps |
| `ping_ms` | `REAL` | Ping latency in ms |
| `jitter_ms` | `REAL` | Jitter in ms |
| `server` | `TEXT` | Test server used |

### presence_events

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `device_ip` | `TEXT` | Device IP address |
| `mac` | `TEXT` | MAC address (nullable) |
| `hostname` | `TEXT` | Hostname (nullable) |
| `event_type` | `TEXT` | "online" or "offline" |
| `timestamp` | `INTEGER` | Unix timestamp |

### blocked_devices

| Column | Type | Constraints | Description |
|--------|------|-------------|-------------|
| `ip` | `TEXT` | PRIMARY KEY | Blocked device IP |
| `mac` | `TEXT` | | MAC address (nullable) |
| `blocked_at` | `INTEGER` | | Unix timestamp |
| `reason` | `TEXT` | | Block reason (nullable) |

### schedule_rules

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `device_ip` | `TEXT` | Device IP to block |
| `block_start_hour` | `INTEGER` | Start hour (0-23) |
| `block_end_hour` | `INTEGER` | End hour (0-23) |
| `days_of_week` | `TEXT` | Comma-separated day names |
| `enabled` | `INTEGER` | Boolean (0/1) |
| `created_at` | `INTEGER` | Unix timestamp |

### isp_records

| Column | Type | Description |
|--------|------|-------------|
| `id` | `INTEGER` (PK) | Auto-increment ID |
| `timestamp` | `INTEGER` | Unix timestamp |
| `download_mbps` | `REAL` | Download speed in Mbps |
| `upload_mbps` | `REAL` | Upload speed in Mbps |
| `ping_ms` | `REAL` | Ping latency in ms |
| `jitter_ms` | `REAL` | Jitter in ms |
| `public_ip` | `TEXT` | Public IP address (nullable) |
| `isp_name` | `TEXT` | ISP name (nullable) |
| `server` | `TEXT` | Test server (nullable) |
