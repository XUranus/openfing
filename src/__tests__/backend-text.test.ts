import { describe, it, expect } from 'vitest';
import {
  localizeSecurityFinding,
  localizeRouterVuln,
  localizeRouterCheck,
  localizeCameraReason,
  localizePrivacyFinding,
  localizeTimelineDetail,
} from '../i18n/backendText';

describe('backendText localization', () => {
  it('localizes security findings for zh-CN while keeping port', () => {
    const out = localizeSecurityFinding(
      {
        severity: 'High',
        title: 'Telnet service exposed',
        description: 'Telnet transmits all data including passwords in cleartext',
        port: 23,
        recommendation: 'Disable Telnet and use SSH (port 22) instead',
      },
      'zh-CN',
    );
    expect(out.title).toBe('Telnet 服务暴露');
    expect(out.description).toContain('密码');
    expect(out.recommendation).toContain('SSH');
    expect(out.port).toBe(23);
  });

  it('localizes static and dynamic router vulnerabilities', () => {
    const upnp = localizeRouterVuln(
      {
        severity: 'High',
        title: 'UPnP/SSDP exposed on router',
        description: 'UPnP allows devices to automatically configure port forwarding. Malware can exploit this to open ports to the internet without your knowledge.',
        recommendation: 'Disable UPnP on the router unless specifically needed.',
      },
      'zh-CN',
    );
    expect(upnp.title).toBe('路由器暴露了 UPnP/SSDP');
    expect(upnp.description).toContain('端口转发');

    const alt = localizeRouterVuln(
      {
        severity: 'Medium',
        title: 'Alternative HTTP port open on router',
        description: 'Port 8443 is open, which may indicate a secondary web management interface or proxy service.',
        recommendation: 'Verify this service is intentional and secured.',
      },
      'zh-CN',
    );
    expect(alt.description).toContain('8443');

    const multi = localizeRouterVuln(
      {
        severity: 'Critical',
        title: 'Multiple management ports exposed: Telnet, HTTP Proxy, HTTPS Alt, RDP',
        description: 'Multiple management services are accessible. If remote management is enabled, this dramatically increases attack surface.',
        recommendation: 'Disable remote management on the router. Use VPN for remote access.',
      },
      'zh-CN',
    );
    expect(multi.title).toContain('HTTP 代理');
    expect(multi.title).toContain('HTTPS 备用');
  });

  it('localizes router security checks', () => {
    const out = localizeRouterCheck(
      {
        name: 'SSH up to date',
        passed: false,
        severity: 'Medium',
        description: 'SSH server version is outdated',
      },
      'zh-CN',
    );
    expect(out.name).toBe('SSH 已更新');
    expect(out.description).toBe('SSH 服务器版本过旧');
  });

  it('localizes camera findings and reasons', () => {
    expect(localizeCameraReason('Known camera vendor OUI: 00:12:16', 'zh-CN')).toBe('已知摄像头厂商 OUI：00:12:16');
    expect(localizeCameraReason('Camera port 554 open (RTSP)', 'zh-CN')).toBe('摄像头端口 554 开放（RTSP）');
    expect(localizeCameraReason("Banner contains 'rtsp': RTSP/1.0 200 OK", 'zh-CN')).toContain('rtsp');
    expect(localizeCameraReason('Camera vendor: Hikvision', 'zh-CN')).toBe('摄像头厂商：Hikvision');
    expect(localizeCameraReason('Device classified as camera by fingerprinting', 'zh-CN')).toContain('摄像头');
  });

  it('localizes privacy findings', () => {
    const cam = localizePrivacyFinding(
      {
        severity: 'High',
        category: 'Camera',
        title: 'Potential IP Camera Detected',
        description: 'cam-1 (192.168.1.5) — RTSP port open',
        ip: '192.168.1.5',
        mac: null,
      },
      'zh-CN',
    );
    expect(cam.category).toBe('摄像头');
    expect(cam.title).toBe('检测到潜在 IP 摄像头');
    expect(cam.description).toContain('RTSP 端口开放');

    const evil = localizePrivacyFinding(
      {
        severity: 'Medium',
        category: 'Evil Twin',
        title: 'Potential Evil Twin: "MyWiFi"',
        description: '2 APs with different vendors detected: AA:BB, CC:DD',
        ip: null,
        mac: null,
      },
      'zh-CN',
    );
    expect(evil.category).toBe('仿冒热点');
    expect(evil.title).toContain('MyWiFi');
    expect(evil.description).toContain('2');
  });

  it('localizes timeline details', () => {
    expect(localizeTimelineDetail('device_online', 'MyPhone (192.168.1.5) came online', 'zh-CN')).toBe(
      'MyPhone (192.168.1.5) 已上线',
    );
    expect(localizeTimelineDetail('new_device', 'New device: Unknown device (192.168.1.9) [unknown MAC]', 'zh-CN')).toBe(
      '新设备：未知设备 (192.168.1.9) [未知 MAC]',
    );
    expect(localizeTimelineDetail('latency_spike', 'Latency spike on 192.168.1.1: 120.5ms', 'zh-CN')).toBe(
      '192.168.1.1 延迟飙升：120.5ms',
    );
    expect(localizeTimelineDetail('internet_down', 'Internet connection lost', 'zh-CN')).toBe('网络连接中断');
    expect(localizeTimelineDetail('auto_block', 'Auto-blocked new device: cam (10.0.0.2)', 'zh-CN')).toContain(
      '已自动阻止新设备',
    );
    expect(localizeTimelineDetail('daily_limit', 'Daily time limit reached (60 min)', 'zh-CN')).toContain('60');
    expect(localizeTimelineDetail('auto_speed_test', '↓95.4 ↑42.1 Mbps, ping 12ms', 'zh-CN')).toContain('95.4');
    // Unknown/user-defined text falls back untouched
    expect(localizeTimelineDetail('automation_rule', '[My Rule] Custom message', 'zh-CN')).toBe(
      '[My Rule] Custom message',
    );
    // English returns the source unchanged
    expect(localizeTimelineDetail('device_online', 'MyPhone (192.168.1.5) came online', 'en')).toBe(
      'MyPhone (192.168.1.5) came online',
    );
  });
});
