import 'dart:convert';
import 'package:flutter/foundation.dart';
import '../models/device.dart';
import '../services/scanner_service.dart';

/// Shared scan state for the entire app.
/// Pages read from this provider instead of managing their own device lists.
class ScanProvider extends ChangeNotifier {
  final ScannerService _service = ScannerService();

  List<Device> _devices = [];

  ScanProvider() {
    // Auto-load interfaces on creation
    loadInterfaces();
  }
  bool _scanning = false;
  String? _error;
  DateTime? _lastScanTime;

  List<Map<String, dynamic>> _interfaces = [];
  Map<String, dynamic>? _selectedInterface;

  List<Device> get devices => _devices;
  bool get scanning => _scanning;
  String? get error => _error;
  DateTime? get lastScanTime => _lastScanTime;
  List<Map<String, dynamic>> get interfaces => _interfaces;
  Map<String, dynamic>? get selectedInterface => _selectedInterface;

  /// Devices currently online
  List<Device> get onlineDevices =>
      _devices.where((d) => d.status == 'online').toList();

  /// Devices without a known vendor
  List<Device> get unknownDevices =>
      _devices.where((d) => d.vendor == null).toList();

  /// Gateway devices
  List<Device> get gateways =>
      _devices.where((d) => d.isGateway).toList();

  /// Load available network interfaces
  Future<void> loadInterfaces() async {
    try {
      _interfaces = await _service.getInterfaces();
      if (_interfaces.isNotEmpty && _selectedInterface == null) {
        _selectedInterface = _interfaces.firstWhere(
          (i) => i['is_loopback'] == false,
          orElse: () => _interfaces.first,
        );
      }
      notifyListeners();
    } catch (e) {
      _error = 'Failed to load interfaces: $e';
      notifyListeners();
    }
  }

  /// Select a network interface for scanning
  void selectInterface(Map<String, dynamic> iface) {
    _selectedInterface = iface;
    notifyListeners();
  }

  /// Scan the local network
  Future<void> startScan() async {
    _scanning = true;
    _error = null;
    notifyListeners();

    try {
      final ifaceJson = _selectedInterface != null
          ? jsonEncode(_selectedInterface)
          : null;
      _devices = await _service.scanNetwork(interfaceJson: ifaceJson);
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
      final ifaceJson = _selectedInterface != null
          ? jsonEncode(_selectedInterface)
          : null;
      final device = await _service.scanHost(ip, interfaceJson: ifaceJson);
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
