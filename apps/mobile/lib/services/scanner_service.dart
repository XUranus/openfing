import '../models/device.dart';

/// Scanner service interface.
/// In production, replace with flutter_rust_bridge FFI calls.
class ScannerService {
  /// Scan the local network and return discovered devices
  Future<List<Device>> scanNetwork() async {
    // TODO: Replace with actual FFI call:
    // final json = await openFingFfi.openfing_scan(interfaceJson);
    // return (jsonDecode(json) as List).map((d) => Device.fromJson(d)).toList();

    // Mock data for development
    await Future.delayed(const Duration(seconds: 2));
    return [
      Device(
        ip: '192.168.1.1',
        mac: 'AA:BB:CC:DD:EE:FF',
        hostname: 'router.local',
        vendor: 'TP-Link',
        deviceType: 'router',
        status: 'online',
        rttMs: 1.2,
        isGateway: true,
        openPorts: [
          Port(number: 80, protocol: 'TCP', state: 'open', service: 'http'),
          Port(number: 443, protocol: 'TCP', state: 'open', service: 'https'),
        ],
      ),
      Device(
        ip: '192.168.1.100',
        mac: '11:22:33:44:55:66',
        hostname: 'MacBook-Pro.local',
        vendor: 'Apple',
        deviceType: 'laptop',
        status: 'online',
        rttMs: 3.5,
        openPorts: [
          Port(number: 22, protocol: 'TCP', state: 'open', service: 'ssh'),
          Port(number: 5000, protocol: 'TCP', state: 'open', service: 'http'),
        ],
      ),
      Device(
        ip: '192.168.1.101',
        mac: '77:88:99:AA:BB:CC',
        hostname: null,
        vendor: 'Samsung',
        deviceType: 'smartphone',
        status: 'online',
        rttMs: 8.1,
      ),
    ];
  }

  /// Scan a specific host for detailed information
  Future<Device> scanHost(String ip) async {
    // TODO: Replace with actual FFI call
    await Future.delayed(const Duration(seconds: 1));
    return Device(
      ip: ip,
      hostname: 'device.local',
      status: 'online',
      rttMs: 5.0,
    );
  }

  /// Run a network speed test
  Future<SpeedTestResult> speedTest() async {
    // TODO: Replace with actual FFI call
    await Future.delayed(const Duration(seconds: 5));
    return SpeedTestResult(
      downloadMbps: 95.4,
      uploadMbps: 42.1,
      pingMs: 12.3,
      jitterMs: 2.1,
      server: 'Cloudflare',
    );
  }
}
