import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Persistent settings for the mobile app using SharedPreferences.
class SettingsProvider extends ChangeNotifier {
  String _theme = 'system';
  int _scanTimeoutMs = 5000;
  int _portConcurrency = 200;
  bool _autoScanOnStart = false;
  bool _notifyNewDevices = true;

  String get theme => _theme;
  int get scanTimeoutMs => _scanTimeoutMs;
  int get portConcurrency => _portConcurrency;
  bool get autoScanOnStart => _autoScanOnStart;
  bool get notifyNewDevices => _notifyNewDevices;

  /// Load settings from persistent storage
  Future<void> load() async {
    final prefs = await SharedPreferences.getInstance();
    _theme = prefs.getString('theme') ?? 'system';
    _scanTimeoutMs = prefs.getInt('scan_timeout_ms') ?? 5000;
    _portConcurrency = prefs.getInt('port_concurrency') ?? 200;
    _autoScanOnStart = prefs.getBool('auto_scan_on_start') ?? false;
    _notifyNewDevices = prefs.getBool('notify_new_devices') ?? true;
    notifyListeners();
  }

  Future<void> setTheme(String value) async {
    _theme = value;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('theme', value);
  }

  Future<void> setScanTimeoutMs(int value) async {
    _scanTimeoutMs = value;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setInt('scan_timeout_ms', value);
  }

  Future<void> setPortConcurrency(int value) async {
    _portConcurrency = value;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setInt('port_concurrency', value);
  }

  Future<void> setAutoScanOnStart(bool value) async {
    _autoScanOnStart = value;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool('auto_scan_on_start', value);
  }

  Future<void> setNotifyNewDevices(bool value) async {
    _notifyNewDevices = value;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool('notify_new_devices', value);
  }
}
