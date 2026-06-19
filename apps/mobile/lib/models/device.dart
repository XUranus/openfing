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
  final String? extraInfo;

  Service({
    required this.name,
    required this.port,
    required this.protocol,
    this.version,
    this.extraInfo,
  });

  factory Service.fromJson(Map<String, dynamic> json) {
    return Service(
      name: json['name'] as String,
      port: json['port'] as int,
      protocol: json['protocol'] as String,
      version: json['version'] as String?,
      extraInfo: json['extra_info'] as String?,
    );
  }
}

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
  final bool isLocal;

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
    this.isLocal = false,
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
      isLocal: json['is_local'] as bool? ?? false,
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
