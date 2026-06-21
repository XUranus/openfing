import 'dart:convert';
import 'package:flutter/foundation.dart';
import '../bridge/native_bridge.dart';
import '../models/device.dart';

/// Scanner service that calls the Rust core via FFI.
/// All heavy work runs on background isolates to keep the UI responsive.
class ScannerService {
  final _bridge = NativeBridge.instance;

  /// Get available network interfaces
  Future<List<Map<String, dynamic>>> getInterfaces() async {
    final json = await compute(_getInterfacesSync, null);
    if (json == null) return [];
    final list = jsonDecode(json) as List;
    return list.cast<Map<String, dynamic>>();
  }

  static String? _getInterfacesSync(_) {
    return NativeBridge.instance.getInterfaces();
  }

  /// Perform a full network scan on the given interface.
  /// If no interface is provided, uses the first non-loopback interface.
  Future<List<Device>> scanNetwork({String? interfaceJson}) async {
    if (interfaceJson == null) {
      final interfaces = await getInterfaces();
      if (interfaces.isEmpty) {
        throw Exception('No network interfaces available');
      }
      final iface = interfaces.firstWhere(
        (i) => i['is_loopback'] == false,
        orElse: () => interfaces.first,
      );
      interfaceJson = jsonEncode(iface);
    }

    final json = await compute(_scanSync, interfaceJson);
    if (json == null) throw Exception('Scan failed: no response from scanner');

    final list = jsonDecode(json) as List;
    return list.map((d) => Device.fromJson(d)).toList();
  }

  static String? _scanSync(String interfaceJson) {
    return NativeBridge.instance.scan(interfaceJson);
  }

  /// Scan a single host for detailed information
  Future<Device> scanHost(String ip, {String? interfaceJson}) async {
    interfaceJson ??= '{}';

    final result = await compute(
      _scanHostSync,
      _ScanHostArgs(interfaceJson, ip),
    );
    if (result == null) throw Exception('Scan failed for $ip');
    return Device.fromJson(jsonDecode(result));
  }

  static String? _scanHostSync(_ScanHostArgs args) {
    return NativeBridge.instance.scanHost(args.interfaceJson, args.ip);
  }

  /// Run a network speed test
  Future<SpeedTestResult> speedTest() async {
    final json = await compute(_speedTestSync, null);
    if (json == null) throw Exception('Speed test failed');
    return SpeedTestResult.fromJson(jsonDecode(json));
  }

  static String? _speedTestSync(_) {
    return NativeBridge.instance.speedTest();
  }
}

class _ScanHostArgs {
  final String interfaceJson;
  final String ip;
  _ScanHostArgs(this.interfaceJson, this.ip);
}
