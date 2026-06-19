/// Scanner service that bridges to the Rust core via FFI.
///
/// In production, this uses flutter_rust_bridge to call the Rust library.
/// This mock implementation provides the interface for UI development.

class Device {
  final String ip;
  final String? mac;
  final String? hostname;
  final String? vendor;
  final String deviceType;
  final String? osGuess;
  final List<Port> openPorts;
  final List<Service> services;
  final String status;
  final double? rttMs;
  final bool isGateway;

  Device({
    required this.ip,
    this.mac,
    this.hostname,
    this.vendor,
    this.deviceType = 'unknown',
    this.osGuess,
    this.openPorts = const [],
    this.services = const [],
    this.status = 'unknown',
    this.rttMs,
    this.isGateway = false,
  });

  factory Device.fromJson(Map<String, dynamic> json) {
    return Device(
      ip: json['ip'] as String,
      mac: json['mac'] as String?,
      hostname: json['hostname'] as String?,
      vendor: json['vendor'] as String?,
      deviceType: json['device_type'] as String? ?? 'unknown',
      osGuess: json['os_guess'] as String?,
      openPorts: (json['open_ports'] as List<dynamic>?)
              ?.map((p) => Port.fromJson(p))
              .toList() ??
          [],
      services: (json['services'] as List<dynamic>?)
              ?.map((s) => Service.fromJson(s))
              .toList() ??
          [],
      status: json['status'] as String? ?? 'unknown',
      rttMs: (json['rtt_ms'] as num?)?.toDouble(),
      isGateway: json['is_gateway'] as bool? ?? false,
    );
  }
}

class Port {
  final int number;
  final String protocol;
  final String state;
  final String? service;
  final String? banner;

  Port({
    required this.number,
    required this.protocol,
    required this.state,
    this.service,
    this.banner,
  });

  factory Port.fromJson(Map<String, dynamic> json) {
    return Port(
      number: json['number'] as int,
      protocol: json['protocol'] as String,
      state: json['state'] as String,
      service: json['service'] as String?,
      banner: json['banner'] as String?,
    );
  }
}

class Service {
  final String name;
  final int port;
  final String protocol;
  final String? version;

  Service({
    required this.name,
    required this.port,
    required this.protocol,
    this.version,
  });

  factory Service.fromJson(Map<String, dynamic> json) {
    return Service(
      name: json['name'] as String,
      port: json['port'] as int,
      protocol: json['protocol'] as String,
      version: json['version'] as String?,
    );
  }
}

class SpeedTestResult {
  final double downloadMbps;
  final double uploadMbps;
  final double pingMs;
  final double jitterMs;
  final String server;

  SpeedTestResult({
    required this.downloadMbps,
    required this.uploadMbps,
    required this.pingMs,
    required this.jitterMs,
    required this.server,
  });

  factory SpeedTestResult.fromJson(Map<String, dynamic> json) {
    return SpeedTestResult(
      downloadMbps: (json['download_mbps'] as num).toDouble(),
      uploadMbps: (json['upload_mbps'] as num).toDouble(),
      pingMs: (json['ping_ms'] as num).toDouble(),
      jitterMs: (json['jitter_ms'] as num).toDouble(),
      server: json['server'] as String,
    );
  }
}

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
