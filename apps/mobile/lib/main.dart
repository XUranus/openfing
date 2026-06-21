import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'bridge/native_bridge.dart';
import 'providers/scan_provider.dart';
import 'providers/settings_provider.dart';
import 'app.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // Initialize the Rust native library
  NativeBridge.instance.init();

  // Load persisted settings
  final settingsProvider = SettingsProvider();
  await settingsProvider.load();

  runApp(
    MultiProvider(
      providers: [
        ChangeNotifierProvider(create: (_) => ScanProvider()),
        ChangeNotifierProvider.value(value: settingsProvider),
      ],
      child: const OpenFingApp(),
    ),
  );
}
