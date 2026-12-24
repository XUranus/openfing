# OpenFing Desktop E2E 测试报告

- 日期：2026-12-23
- 版本：分支 `refactor/flatten-desktop-android`，提交 `f0d65ae` 之后的工作区
- 环境：Arch Linux / Plasma Wayland（Xwayland `:1`），窗口 1200×800，最小尺寸 800×600
- 启动方式：`GDK_BACKEND=x11 DISPLAY=:1 WEBKIT_DISABLE_COMPOSITING_MODE=1 target/debug/openfing-desktop`
- 权限：通过 sudo 为调试二进制设置 `cap_net_raw,cap_net_admin+ep`
- 说明：已清空测试产生的备注、规则与导出文件，并恢复 API 为关闭状态

## 一、测试覆盖

| 模块 | 操作 | 结果 |
| --- | --- | --- |
| Dashboard | 首屏加载、手动 Scan Network、KPI/表格刷新 | 通过（存在状态统计 bug，见 #1、#9） |
| Devices | 列表、搜索 "xiaomi"、CSV/JSON 导出 | 通过（布局裁剪，见 #3） |
| Device Detail | 自动扫描、备注编辑保存、Wake on LAN、自定义 TCP 端口扫描、UDP 扫描、History 跳转 | 通过（见 #6、#10、#11） |
| Device History | 24h Uptime、事件列表 | 显示异常（i18n 占位符未替换，见 #8） |
| Topology | 拓扑图渲染 | 所有节点显示 OFF / 虚线（见 #1） |
| Presence | 列表、Home/Away 切换、查看 Activity History | 通过 |
| Timeline | 事件列表 | 通过（新设备描述缺少 vendor/model 信息） |
| Speed Test | 运行测速并写入历史 | 通过，耗时约 36s；存在布局/进度细节问题（见 #12） |
| Security | 加载发现项 | 列表正常，KPI 卡片文字重叠（见 #4） |
| Insights | 加载建议列表 | 通过 |
| History | 扫描历史与图表 | 通过；单次扫描耗时 ~57s（见 #7） |
| DNS Benchmark | 运行 11 个 DNS 服务器测试 | 通过；结果全为 ~0.7ms，需结合网络环境确认（见 #13） |
| Traceroute | 输入 1.1.1.1 执行 | 返回 30 跳全 `*`、0.7s，明显异常（见 #5） |
| Health | Run Health Check | 通过，score 75/100；KPI 重叠（见 #4），DNS leak/MTU 为简化实现 |
| Outages | 空状态 | 通过 |
| Parental Controls | 添加 22:00–07:00 全周规则、删除规则 | 通过，刷新后规则正确消失 |
| ISP Benchmark | 历史数据展示 | 通过 |
| WiFi | 进入页面自动扫描、点击 Scan | 失败：`No such file or directory (os error 2)`（见 #14） |
| Bandwidth | 设备列表、历史图表 | 通过；实时带宽显示 0/极小值，数据来源于粗略估算 |
| Automation | 添加 LogEvent 规则、置灰/启用、删除 | 通过；删除图标几乎不可见（见 #16） |
| Settings | Save 反馈、API 开启/关闭热切换 | 通过；API 开启后 `/api/v1/health|stats|devices/:ip|events` 可用，非法 IP 返回 400，关闭后端口关闭 |
| 窗口尺寸 | 缩小到最小 800×600 | 侧栏底部项目超出首屏（见 #15） |

## 二、问题清单与优化方向

### P0-1. `DeviceStatus` 序列化大小写与前端比较不一致（全站状态错误）
- Rust `DeviceStatus` 序列化为 `"Online"/"Offline"/"Unknown"`，前端却按 `"online"` 比较：
  - `crates/openfing-core/src/model/device.rs:250`
  - `src/pages/Dashboard.tsx:60`、`src/pages/Devices.tsx:80,111`、`src/pages/Topology.tsx:128,129,138`
- 实测现象：
  - Dashboard `ONLINE` KPI 显示 **0**，但表格中所有设备状态为 `Online`；
  - Devices 页所有状态圆点均为灰色；
  - Topology 页面所有节点带红色 `OFF` 角标、连线为虚线，实际设备均在线。
- 修复建议：给 `DeviceStatus` 添加 `#[serde(rename_all = "snake_case")]`（同时统一 `PortState` 输出风格），并补充 Rust↔TS 契约测试；或前端集中做 `status.toLowerCase()` 归一化。
- 截图：`e2e-screenshots/dashboard.png`、`e2e-screenshots/devices.png`、`e2e-screenshots/topology.png`

### P0-2. 关闭自动扫描时，后台 monitor 仍每 60s 执行全量扫描
- Settings 中 `Auto Scan Interval = Off (manual only)`，但 `crates/openfing-core/src/monitor.rs` 将 `0` 当作 60s。
- 日志显示应用启动后每秒级持续扫描：每轮 ARP+ICMP+24 TCP+11 UDP，单轮约 57s，几乎持续占满整个周期。
- 手动点击 Scan 或进入 Device Detail 自动扫描时，与 monitor 扫描并发，日志出现同一设备重复端口扫描（如 `192.168.0.1` 同时两次 24 端口扫描）。
- 优化方向：
  1. 明确 `0` 的语义（真关闭周期扫描，或改名/改文案为“后台监控间隔”），并在 UI 说明；
  2. 增加全局扫描互斥/任务状态：monitor、手动扫描、API、Device Detail 扫描共享单飞到 in-flight 锁，重复触发返回进行中状态或排队；
  3. monitor 仅在前一周期完成后按固定节拍调度，避免长扫描导致背靠背执行。

### P0-3. 页面横向溢出导致按钮/表头/内容被裁剪
- 根因：`.content` 是 flex 子项，缺少 `min-width: 0` 与 `overflow-x: hidden`；长内容（SSDP banner、表格、flex 输入框）把内容整体撑宽，整页出现横向滚动条或右侧元素被窗口切掉。
- 实测现象：
  - DNS Benchmark 页 `Run Benchmark` 按钮右侧被裁；
  - Traceroute 页 `Trace` 按钮右侧被裁；
  - Device Detail 的 `Scan UDP` 按钮被裁；Open Ports 中 SSDP banner 撑出表格；
  - Devices 表头 `STATUS` 显示为 `STATU`；Speed Test 页底部出现横向滚动条。
- 建议 CSS（`src/styles/global.css`）：
  - `.content { min-width: 0; overflow-x: hidden; }`
  - `.table-wrap { overflow-x: auto; }`，长文本列（`.banner`）使用 `overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: ...` 或 `overflow-wrap: anywhere`；
  - `.custom-port-input { min-width: 0; }`，`.custom-port-controls` 允许换行，按钮 `flex-shrink: 0`；
  - `.page-header` / `.header-actions` 全局允许 `flex-wrap: wrap`。
- 截图：`e2e-screenshots/dns-benchmark.png`、`e2e-screenshots/traceroute.png`、`e2e-screenshots/device-detail-ports.png`、`e2e-screenshots/devices.png`

### P0-4. 多页 KPI 卡片数值与标签粘连重叠
- 根因：`.kpi-value`、`.kpi-label` 是 `<span>` 且 CSS 没有 `display:block` 或父容器 flex column（`src/styles/global.css:546-566`）。
- 影响页面：Security（`11TOTAL FINDINGS`、`0CRITICAL`）、DNS（`11SERVERS TESTED`、`BaiduDNSFASTEST SERVER`）、Traceroute（`30HOPS`、`0.7sTOTAL TIME`）、Health（`118.5msINTERNET LATENCY`、`1500MTU (BYTES)`）。
- 修复：`.kpi-body { display:flex; flex-direction:column; gap:2px; min-width:0; }` 或给 `.kpi-value/.kpi-label { display:block; }`。
- 截图：`e2e-screenshots/security.png`、`e2e-screenshots/dns-benchmark.png`、`e2e-screenshots/traceroute.png`、`e2e-screenshots/health.png`

### P0-5. Traceroute 30 跳全部 `*` 且仅耗时 0.7s
- 现象：对 `1.1.1.1` 执行 Traceroute，界面返回 `30 HOPS`、`0.7s`，每行 IP/主机名/RTT 都是 `*`/`-`，没有任何错误提示。
- 原因分析：
  - `crates/openfing-core/src/network/traceroute.rs` 的 `probe_once` 收到任意一个 ICMP 包就立即 `bail!`，不会循环读取直到超时；后台 monitor 的 ICMP ping sweep 正好持续产生 ICMP 包，导致每个 probe 立刻被判 “unrelated ICMP packet”；
  - 30 跳 × 3 probe 在 0.7s 内返回，与正常超时（每跳 2s）矛盾，说明全部提前失败而非真实超时。
- 优化方向：
  1. `recvfrom` 循环读取直到 deadline，忽略不匹配的 ICMP，而不是直接失败；
  2. 记录并展示最后致命错误（如无法创建 raw socket/权限不足），避免静默全 `*`；
  3. reverse DNS 已加 500ms 超时，建议改为后台异步补齐，先返回 IP/RTT；
  4. 并发/复用 socket 降低耗时与权限需求。

### P0-6. Device Detail 探针数据未展示，设备看起来“Unknown”
- API 实测 `GET /api/v1/devices/192.168.0.1` 返回了 `http_title: "TL-WDR6500千兆版"`、`http_server`、`first_seen`、`last_seen` 等字段；
- Device Detail 仅展示 vendor/model/type/OS/gateway，192.168.0.1 显示 `Vendor Unknown`、`OS Unknown`、model 为空，尽管已通过 HTTP title 成功识别为 Router（页面 Type 为 Router）；
- `src/types.ts` 的 `Device` 也缺少 `netbios_name/snmp_sys_descr/upnp_*/http_server/http_title` 字段，前端没有可用类型。
- 建议：
  - 增加 “Identification / Probes” 区块展示 HTTP title/server、UPnP friendly/model/deviceType、SNMP sysDescr、NetBIOS name；
  - 将 `http_title` 等作为 `device_model` 的候选来源（目前模型仅来自 mDNS/UPnP）；
  - 补齐 TS 类型，保证 API 返回字段与前端一致。

### P0-7. 扫描耗时过长且进度反馈粗
- 默认 `scan_timeout_ms=5000`，ICMP 对每个主机连续 ping 2 次，每次 5s 超时；/24 网段按 64 分块 -> 实测单次完整扫描 57s（History 页面可见 57.8s / 56.8s）。
- UI 进度仅 `get_scan_progress` 的文案 “Scanning wlp3s0...”，从扫描开始到结束几乎不变；无取消按钮。
- 优化方向：
  - `scan_timeout_ms` 作为“每主机总预算”，一次 echo 失败即判不可达或将 2 次 ping 并行；
  - 对 ARP 已发现的设备无需再做全量 ICMP 超时探测；按阶段上报发现数/当前阶段；
  - 增大 ping 并发（当前 64），复用单 Client/socket；扫描可取消（Cancel token）；
  - 对 /24 可考虑先 ARP 后只对缺失 IP 做 ICMP。
- 截图：`e2e-screenshots/dns-benchmark.png` 中并未显示，但 History 页耗时与日志时间一致。

### P0-8. Device History 时间占位符未插值
- 现象：事件行显示 `Online   {n}m ago`（用户直接看到花括号）。
- 原因：`src/i18n/locales/*.ts` 的 `time.secondsAgo/minutesAgo/hoursAgo/daysAgo` 使用单花括号 `{n}`，而 `src/i18n/index.tsx:60-66` 只替换 `{{key}}`。
- 五个语言文件都受影响，修复为 `{{n}}`。
- 截图：`e2e-screenshots/device-history.png`

### P1-9. 启动后 Dashboard 不显示 DB 中已有设备 / monitor 结果不通知前端
- 应用启动时后端日志显示 `Loaded 6 devices from database`，且 monitor 已开始扫描，但 Dashboard KPI 和列表均为空，直到手动点击 Scan Network 才显示 6 台设备。
- 原因：前端仅在 `scan_network` 返回时写入 `ScanContext.devices`，没有初始化拉取缓存设备/监听 monitor 更新。
- 修建议：新增 `get_devices`/复用 `get_all_presence` 或监听后端事件在启动时填充上下文；monitor 每轮扫描后可向前端 emit 事件或让 `get_monitor_events` 带最新设备快照。

### P1-10. 后台监控开始即全量扫描、且扫描事件 UI 需等待打开 Timeline
- Timeline 中已有历史 NEW DEVICE 记录；首次运行 UI 在启动阶段没有任何“正在后台扫描”指示（只有 Dashboard 手动 Scan 后有）。
- 建议：monitor 扫描状态同步到 `scan_progress`/事件；或首屏显示缓存数据后再后台刷新。

### P1-11. 设备列表重复 IP/MAC 与主机名异常
- 实机结果中 `192.168.0.106` 与 `192.168.0.114` 拥有相同 MAC `C8:8A:D8:12:66:1A`，hostname 为 `127` / `127.local.`，在列表/拓扑中作为两台设备重复展示。
- 建议：明确多 IP 同 MAC（多接口/代理 ARP）的呈现策略（同设备聚合或标注同一 MAC）；排查 hostname `127` 来源（mDNS/reverse DNS 结果过滤）；Topology 按 MAC/发现来源去重。

### P1-12. Speed Test 状态/进度细节
- 实测耗时约 36s（1724ms 延迟探测 + 5 次 jitter + 10MB 下载 + 5MB 上传），期间按钮仅显示 `Testing...`，文字在圆形按钮内被裁切；无阶段显示/取消。
- 结果页卡片下方出现极小的 `— ~` 趋势占位（`TrendIndicator` diff<5% 时），可读性差；建议明确标注“与历史均值持平”或隐藏。
- 延迟包含完整 HTTP 请求耗时（TLS/服务器响应），建议改为 TCP 建连/HTTP HEAD 或 ICMP RTT，并把测速与延迟分开显示。
- 截图：`e2e-screenshots/health.png` 展示的是 Health；Speed Test 结果见 `/tmp/speed_done3.png`（未归档）。

### P1-13. DNS Benchmark 结果全部 ~0.7ms，需确认环境差异
- 11 个 DNS 服务器（含 1.1.1.1/8.8.8.8/223.5.5.5 等）结果均为 100% 成功、0.7–0.8ms，异常一致；可能本机存在透明 DNS 代理，但也可能是查询未真正到达目标。
- 建议：在报告中标注探测路径；增加 TTL/返回 IP 校验或展示响应摘要，区分缓存劫持与真实测速；对超时/失败服务器 UI 显示 N/A 而不是 9999ms。

### P1-14. WiFi Analysis 直接暴露底层 OS 错误
- 当前系统没有 `iw`（存在 `nmcli`），页面自动扫描后红色错误条显示 `No such file or directory (os error 2)`，没有引导。
- 建议：启动时探测 `iw`/`nmcli` 可用性，缺失时显示“请安装 iw 或使用 nmcli”并禁用按钮；实现 nmcli 解析 fallback；扫描错误包装为可读消息。
- 截图：`e2e-screenshots/wifi-error.png`

### P1-15. 最小窗口 800×600 时侧栏底部导航不可见
- 19 个导航项在 600px 高度下只显示到 Parental，ISP/WiFi/Bandwidth/Automation/Settings 在首屏外；虽然 `.sidebar` 有 `overflow-y:auto`，但无可见滚动条/提示，容易被认为功能缺失。
- 建议：压缩导航项间距或启用分组/图标模式；提高窗口最小高度；或显示自定义细滚动条提示。
- 截图：`e2e-screenshots/small-800x600.png`

### P1-16. Automation 规则卡片删除图标几乎不可见
- 规则卡片右上角亮/暗切换图标正常，但垃圾桶图标在浅色主题下几乎白色，对比度极低（疑似 `--error` 配色/白色继承）。
- 建议：检查 `.btn-icon` 颜色变量与 SVG `color` 优先级，增加 hover 背景/描边，提升可访问性。
- 截图：`e2e-screenshots/automation.png`

### P2-17. 其他细节
- **API 文案**：Settings 写 “Allow external tools to query devices via HTTP”，实际只绑定 `127.0.0.1`（安全默认值正确，但文案易误解为可远程访问）。
- **Auto Scan Interval 文案**见 P0-2。
- **Security 页**：11 findings/5 high 但每个设备每端口独立成条（SMB 139/445 重复），可考虑按端口组聚合；`3 Finding(s)` 单复数写法可优化。
- **日志噪声**：每轮每设备输出 `UDP scan complete: 11 open|filtered ports`，建议 debug 级别或只显示 Open 数量；`libayatana-appindicator is deprecated` 启动告警来自依赖。
- **Bandwidth 页**：首次/无样本时所有设备 0 Mbps，History 仅 B/s 小值；界面缺少“估算”说明（`measure_device_bandwidth` 目前按网卡总量平均分配给设备）。
- **Health**：`dns_leak_detected` 恒 false、`discover_mtu` 恒 1500 仍展示为检测结果，建议标注近似/隐藏。
- **API 测试补充**：已验证 `/health`、`/stats`、`/devices/:ip`、`/events`、非法 IP 400、开启/关闭热切换；`/api/v1/scan` 会触发 ~57s 全量扫描未做端到端验证。

## 三、建议修复顺序

1. P0-1 DeviceStatus 序列化大小写（一行修复，影响 Dashboard/Devices/Topology）。
2. P0-4 KPI 重叠 + P0-3 横向溢出（CSS 集中修复，影响几乎所有页面）。
3. P0-2 monitor 频率语义 + 全局扫描互斥，配合 P0-7 ICMP 超时压缩扫描时间。
4. P0-8 多语言占位符、P0-5 Traceroute recv 循环、P0-6 探针字段展示。
5. P1-9 启动加载缓存设备、P1-14 WiFi 错误提示与 nmcli fallback、P1-15 侧栏适配小窗口。

## 四、截图索引

所有截图位于 `docs/e2e-screenshots/`：

- `dashboard.png` — Online KPI=0 但所有行 Online
- `devices.png` — 灰色状态点、STATUS 表头裁剪
- `topology.png` — 在线设备全部 OFF/虚线
- `security.png` — KPI 数值与标签粘连
- `dns-benchmark.png` — 按钮右侧裁剪、KPI 粘连
- `traceroute.png` — 30 跳全 `*`、KPI 粘连、按钮裁剪
- `health.png` — 多个 KPI 标签粘连
- `device-detail.png` / `device-detail-ports.png` — 探针信息未展示、Scan UDP 裁剪、banner 溢出
- `device-history.png` — `{n}m ago` 未插值
- `automation.png` — 删除图标对比度极低
- `wifi-error.png` — 底层 OS error 直接展示
- `settings.png` — Settings 顶部布局（整体正常）
- `small-800x600.png` — 侧栏底部项目超出首屏

## 五、修复结果（二次验证）

以下问题已修复并重新构建前后端做了回归验证：

| 原问题 | 修复内容 | 回归结果 |
| --- | --- | --- |
| P0-1 状态大小写 | `DeviceStatus` 加 `snake_case`，`PortState` 统一小写（`open`/`open_filtered`），补序列化契约测试 | Dashboard Online=6（含 1 离线）、Devices 绿/灰点正确、Topology 不再全 OFF；见 `fixed-dashboard.png`、`fixed-devices.png` |
| P0-2 后台扫描与设置矛盾 | `auto_scan_interval_secs=0` 时 monitor 仅执行本地规则/限额/测速，不再网络扫描；日志输出 `periodic auto scan disabled (manual scans only)` | 启动后 8s 无 ARP/端口扫描日志 |
| P0-2/P0-7 重复扫描/耗时/进度/取消 | `ScannerState` 增加 `scan_lock` 互斥与 `scan_cancel`；Scanner 增加 phase 进度回调；ICMP sweep 共享单个 `surge-ping::Client` + 256 并发、每主机总超时；Device Detail 有缓存时不再自动重扫；新增 Rescan/Cancel 按钮与 `get_devices`/`cancel_scan`/`cancel_speed_test` 命令 | 手动扫描从 ~57s 降至 ~27s；点击 Cancel 后提示不再残留、扫描立即终止；Dashboard 启动即显示 DB 缓存 7 台设备 |
| P0-3 横向溢出/裁剪 | `.content { min-width:0; overflow-x:hidden }`、`.table-wrap { overflow-x:auto }`、`.banner` inline-block 省略、custom port 控件换行/`min-width:0`、Devices 列宽调整、page-header 换行 | Devices STATUS 列完整、Device Detail 按钮/长 banner 不再溢出；见 `fixed-devices.png`、`fixed-device-detail.png` |
| P0-4 KPI 粘连 | `.kpi-body` 改为纵向 flex，`.kpi-value/.kpi-label` block | Security/DNS/Traceroute/Health KPI 全部正常；见 `fixed-security.png`、`fixed-dns.png`、`fixed-traceroute.png`、`fixed-health.png` |
| P0-5 Traceroute 全 `*` | `probe_once` 改为在 deadline 内循环 `recvfrom`，忽略无关 ICMP，不再因后台 ping 包立即失败；失败时返回明确错误；探测超时/次数调优 | `1.1.1.1` 返回 1 跳 `one.one.one.one` 75.5ms；见 `fixed-traceroute.png` |
| P0-6 探针字段未展示 | `Device` TS 类型补全；Device Detail 展示 Web 标题/HTTP Server/UPnP Model/NetBIOS/SNMP；HTTP title 回填 `device_model` | Device Detail 显示 NetBIOS Name 等字段；见 `fixed-device-detail.png` |
| P0-8 时间占位符 | 5 个语言包 `time.*` 由 `{n}` 改为 `{{n}}` | Device History 显示 `2h ago`；见 `fixed-device-history.png` |
| P1-9 启动缓存空白 | 新增 `get_devices` 命令；前端启动加载缓存设备，monitor 事件轮询后刷新设备列表 | 启动即显示 7 台设备与正确状态统计 |
| P1-14 WiFi 原始 OS 错误 | `iw` 缺失/失败时回退 `nmcli` 解析（含转义 BSSID、dBm 换算、连接标记），并给出友好错误；新增缺失的 channel chart CSS | 本机无 `iw` 时成功扫描并展示 11–16 个网络；见 `fixed-wifi.png` |
| P1-15 小窗侧栏 | 新增 `@media (max-height: 720px)` 紧凑侧栏样式 | 800×600 下 19 个导航项全部可见；见 `fixed-small-800x600.png` |
| P1-16 Automation 图标 | `--error` 改为 `--danger`，补全 `.btn-icon` 样式 | 删除图标可见，带 hover 反馈 |
| P1-12 测速按钮/涟漪 | 按钮尺寸/内边距修正；移除错误 class 导致的全屏椭圆涟漪；新增 Cancel 按钮与 `cancel_speed_test` | 文字不再裁切，涟漪为圆形，测试中可取消 |
| 其他 | Health MTU 改为 Linux DF 二进制探测（失败显示 N/A 而非假 1500）；DNS 失败显示 N/A；UDP 日志降噪；Settings 保存后回读 sanitized 值；API 提示文案明确仅本机；Bandwidth 增加估算说明；Scan 取消不再弹红错 | 四类校验全绿 |

验证命令：
- `cargo clippy --workspace --all-targets -- -D warnings`（通过）
- `cargo test --workspace`（84 core tests）✅
- `npx tsc --noEmit`（通过）
- `npm test`（16 files / 91 tests）✅
- `npm run build`（通过）
