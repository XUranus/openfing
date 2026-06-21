---
title: Platform Module
sidebar_position: 6
---

import Mermaid from '@site/src/components/Mermaid';


# Platform Module

The `platform` module abstracts OS-specific networking primitives behind a unified interface.

## Platform Differences

<Mermaid chart={`graph TB
    subgraph "Linux"
        L_RAW[AF_PACKET sockets]
        L_GW["/proc/net/arp"]
        L_BW["/proc/net/dev"]
        L_PRIV[polkit / setcap]
    end

    subgraph "macOS"
        M_RAW[BPF devices]
        M_GW[route command]
        M_BW[netstat]
        M_PRIV[root / Authorization]
    end

    subgraph "Windows"
        W_RAW[Npcap library]
        W_GW[iphlpapi]
        W_BW[GetIfTable]
        W_PRIV[UAC elevation]
    end

    style L_RAW fill:#0f3460,stroke:#00d2ff,color:#fff
    style M_RAW fill:#0f3460,stroke:#7877c6,color:#fff
    style W_RAW fill:#0f3460,stroke:#ff6b6b,color:#fff`} />

## Linux (`linux.rs`)

### Raw Sockets
Linux uses `AF_PACKET` sockets for ARP scanning:
```rust
let sock = unsafe {
    libc::socket(
        libc::AF_PACKET,
        libc::SOCK_RAW,
        libc::ETH_P_ALL.to_be() as i32,
    )
};
```

### Gateway MAC Resolution
Reads from `/proc/net/arp`:
```rust
// Parse /proc/net/arp to find gateway MAC
// Format: IP HWType Flags HWAddress Mask Device
// 192.168.1.1 0x1 0x2 aa:bb:cc:dd:ee:ff * eth0
```

### Bandwidth Stats
Reads from `/proc/net/dev`:
```rust
// Parse /proc/net/dev for per-interface byte counters
// eth0: rx_bytes tx_bytes rx_packets tx_packets ...
```

### Privilege Elevation
Uses `polkit` with `pkexec` to show a GUI password dialog:
```rust
Command::new("pkexec")
    .args(&["setcap", "cap_net_raw+ep", &binary_path])
    .status()?;
```

:::warning
On Linux, raw sockets require `CAP_NET_RAW` capability. OpenFing uses `polkit` to request elevation via a system password dialog. Without elevation, ARP scanning falls back to ICMP-only mode.
:::

## macOS (`macos.rs`)

### Raw Packets
Uses BPF (Berkeley Packet Filter) devices:
```rust
let fd = unsafe {
    libc::open(b"/dev/bpf0\0".as_ptr() as *const _, libc::O_RDWR)
};
```

### Gateway Discovery
Parses `route -n get default` output.

### Permissions
Requires running as `root` or with specific network entitlements.

## Windows (`windows.rs`)

### Raw Packets
Requires [Npcap](https://npcap.com/) installed:
```rust
// Uses pcap_open_live() from Npcap DLL
// Falls back gracefully if Npcap not installed
```

### Network Info
Uses `GetAdaptersAddresses` from `iphlpapi.dll` via `windows` crate.

### Permissions
Requires Administrator elevation via UAC prompt.

## Cross-Platform Interface

All platform modules implement the same interface:

```rust
pub trait PlatformOps {
    fn get_default_interface() -> Result<NetworkInterface>;
    fn get_gateway_mac() -> Result<MacAddr>;
    fn create_raw_socket() -> Result<RawSocket>;
}
```

The core library calls these through `cfg` attributes:
```rust
#[cfg(target_os = "linux")]
use platform::linux as platform_impl;

#[cfg(target_os = "macos")]
use platform::macos as platform_impl;

#[cfg(target_os = "windows")]
use platform::windows as platform_impl;
```
