---
slug: /
sidebar_position: 1
---

# OpenFing 文档

欢迎使用 **OpenFing** — 一个开源、跨平台的网络扫描器和安全工具，作为 Fing 的现代替代方案。

## 什么是 OpenFing？

OpenFing 可以发现网络上的所有设备，通过 MAC 供应商查询、端口扫描和 Banner 分析来识别它们，然后监控它们的安全威胁 — 全部通过一个桌面或移动应用完成。

## 主要功能

| 功能 | 描述 |
|------|------|
| **设备发现** | ARP 扫描 + ICMP Ping 扫描发现本地子网上的设备 |
| **端口扫描** | TCP/UDP 端口扫描及服务识别 |
| **设备指纹** | MAC 供应商（1500+ OUI 条目）、TTL 检测操作系统、Banner 抓取 |
| **mDNS 发现** | 浏览 12 种服务类型（AirPlay、Chromecast、打印机等） |
| **安全扫描** | 隐藏摄像头检测、路由器漏洞检查、风险评估 |
| **网络监控** | 实时在线状态跟踪、新设备告警、事件时间线 |
| **速度测试** | 下载/上传速度测量及历史记录 |
| **DNS 基准测试** | 测试 7 个公共 DNS 服务器的延迟和可靠性 |
| **Traceroute** | ICMP 路由跟踪及逐跳延迟 |
| **ISP 基准测试** | 速度测试 + ISP 检测及基线对比 |
| **网络健康** | 基于网关、延迟、抖动、丢包、DNS 的 0-100 评分 |
| **设备阻止** | 基于 ARP 的设备阻止功能 |
| **家长控制** | 基于时间表的设备阻止 |
| **洞察引擎** | 基于规则的安全、性能、可靠性分析 |
| **通知** | SMTP 邮件 + Webhook 告警 |

## 快速链接

- **[安装指南](./getting-started/installation)** — 从源码构建
- **[快速开始](./getting-started/quick-start)** — 运行你的第一次网络扫描
- **[架构概览](./architecture/overview)** — 了解系统设计
- **[核心库](./core/overview)** — 深入 Rust 扫描引擎
- **[API 参考](./api/rpc-endpoints)** — HTTP RPC 和 Tauri 命令参考

## 开源许可

OpenFing 基于 [MIT 许可证](https://github.com/openfing/openfing/blob/main/LICENSE) 发布。
