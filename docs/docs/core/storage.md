---
title: Storage Module
sidebar_position: 5
---

import Mermaid from '@site/src/components/Mermaid';


# Storage Module

The `storage` module provides SQLite-based persistence via the `rusqlite` crate (with bundled SQLite). The schema currently has 12 tables: `devices`, `ports`, `scan_history`, `events`, `speed_tests`, `presence_events`, `blocked_devices`, `schedule_rules`, `isp_records`, `automation_rules`, `daily_usage`, and `bandwidth_samples`. The diagram below shows the core device/port/history tables; probe fields (`netbios_name`, `snmp_sys_descr`, `upnp_*`, `http_*`, `device_model`, `custom_name`, `notes`) are added to `devices` by automatic migration.

## Database Schema

<Mermaid chart={`erDiagram
    devices {
        INTEGER id PK
        TEXT ip
        TEXT mac
        TEXT hostname
        TEXT vendor
        TEXT device_type
        TEXT os_guess
        TEXT status
        REAL rtt_ms
        BOOLEAN is_gateway
        BOOLEAN is_local
        TEXT first_seen
        TEXT last_seen
    }

    ports {
        INTEGER id PK
        TEXT ip
        INTEGER port_number
        TEXT protocol
        TEXT state
        TEXT service
        TEXT banner
    }

    scan_history {
        INTEGER id PK
        TEXT timestamp
        INTEGER device_count
        INTEGER online_count
        INTEGER new_count
    }

    events {
        INTEGER id PK
        TEXT event_type
        TEXT ip
        TEXT description
        TEXT timestamp
    }

    speed_tests {
        INTEGER id PK
        TEXT timestamp
        REAL download_bps
        REAL upload_bps
        REAL latency_ms
    }

    presence_events {
        INTEGER id PK
        TEXT ip
        TEXT mac
        TEXT status
        TEXT timestamp
    }

    blocked_devices {
        INTEGER id PK
        TEXT ip
        TEXT mac
        TEXT reason
        TEXT blocked_at
    }

    schedule_rules {
        INTEGER id PK
        TEXT name
        TEXT device_ip
        TEXT start_hour
        TEXT end_hour
        TEXT days_of_week
        BOOLEAN enabled
    }

    devices ||--o{ ports : "has"
    devices ||--o{ presence_events : "tracks"
    devices ||--o{ blocked_devices : "blocks"`} />

## Key Operations

### Device CRUD

```rust
// Upsert device (insert or update on conflict)
db.upsert_device(&device)?;

// Get all devices with their ports
let devices = db.get_all_devices()?;

// Get single device by IP
let device = db.get_device_by_ip("192.168.1.100")?;
```

### Event Recording

Events are recorded during background monitoring:

```rust
// Record a timeline event
db.record_event(TimelineEvent {
    event_type: "DeviceOnline".into(),
    ip: "192.168.1.100".into(),
    description: "Device came online".into(),
    timestamp: Utc::now(),
})?;
```

### Presence Tracking

Presence events are only recorded on **state transitions** (online→offline or offline→online), not every scan cycle. This prevents flooding the database.

```rust
// Only record if status changed
if previous_status != new_status {
    db.record_presence_event(PresenceEvent {
        ip, mac, status: new_status, timestamp
    })?;
}
```

### Schedule Rules

Schedule rules support day-of-week + hour-based filtering with overnight rule support:

```rust
// Get active rules for current time
// Filters by current day AND current hour
let active = db.get_active_schedule_rules()?;

// Overnight example: block from 10pm to 7am
// start_hour=22, end_hour=7 works correctly
```

## Database Location

| Platform | Path |
|----------|------|
| Linux | `~/.config/openfing/openfing.db` |
| macOS | `~/Library/Application Support/openfing/openfing.db` |
| Windows | `%APPDATA%\openfing\openfing.db` |

The database is created automatically on first run.
