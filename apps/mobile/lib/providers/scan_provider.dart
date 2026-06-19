import 'package:flutter/foundation.dart';
import '../models/device.dart';
import '../services/scanner_service.dart';

/// Shared scan state for the entire app.
/// Pages read from this provider instead of managing their own device lists.
class ScanProvider extends ChangeNotifier {
  final ScannerService _service = ScannerService();

  List<Device> _devices = [];
  bool _scanning = false;
  String? _error;
  DateTime? _lastScanTime;

  List<Device> get devices => _devices;
  bool get scanning => _scanning;
  String? get error => _error;
  DateTime? get lastScanTime => _lastScanTime;

  /// Devices currently online
  List<Device> get onlineDevices =>
      _devices.where((d) => d.status == 'online').toList();

  /// Devices without a known vendor
  List<Device> get unknownDevices =>
      _devices.where((d) => d.vendor == null).toList();

  /// Gateway devices
  List<Device> get gateways =>
      _devices.where((d) => d.isGateway).toList();

  /// Scan the local network
  Future<void> startScan() async {
    _scanning = true;
    _error = null;
    notifyListeners();

    try {
      _devices = await _service.scanNetwork();
      _lastScanTime = DateTime.now();
      _error = null;
    } catch (e) {
      _error = 'Scan failed: $e';
    } finally {
      _scanning = false;
      notifyListeners();
    }
  }

  /// Scan a specific host for detailed info
  Future<Device> scanHost(String ip) async {
    try {
      final device = await _service.scanHost(ip);
      // Update in the list if present
      final idx = _devices.indexWhere((d) => d.ip == ip);
      if (idx >= 0) {
        _devices[idx] = device;
      } else {
        _devices.add(device);
      }
      notifyListeners();
      return device;
    } catch (e) {
      _error = 'Host scan failed: $e';
      notifyListeners();
      rethrow;
    }
  }

  /// Run a speed test
  Future<SpeedTestResult> speedTest() async {
    return await _service.speedTest();
  }

  /// Clear any error message
  void clearError() {
    _error = null;
    notifyListeners();
  }
}
