import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../providers/settings_provider.dart';

class SettingsPage extends StatelessWidget {
  const SettingsPage({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: Consumer<SettingsProvider>(
        builder: (context, settings, _) {
          return ListView(
            children: [
              _sectionHeader(context, 'Appearance'),
              ListTile(
                title: const Text('Theme'),
                trailing: DropdownButton<String>(
                  value: settings.theme,
                  items: const [
                    DropdownMenuItem(value: 'system', child: Text('System')),
                    DropdownMenuItem(value: 'light', child: Text('Light')),
                    DropdownMenuItem(value: 'dark', child: Text('Dark')),
                  ],
                  onChanged: (v) {
                    if (v != null) settings.setTheme(v);
                  },
                ),
              ),

              _sectionHeader(context, 'Scanning'),
              SwitchListTile(
                title: const Text('Auto Scan on Start'),
                value: settings.autoScanOnStart,
                onChanged: settings.setAutoScanOnStart,
              ),
              ListTile(
                title: const Text('Scan Timeout'),
                subtitle: Text('${settings.scanTimeoutMs} ms'),
                trailing: SizedBox(
                  width: 200,
                  child: Slider(
                    value: settings.scanTimeoutMs.toDouble(),
                    min: 1000,
                    max: 15000,
                    divisions: 14,
                    label: '${settings.scanTimeoutMs} ms',
                    onChanged: (v) => settings.setScanTimeoutMs(v.round()),
                  ),
                ),
              ),
              ListTile(
                title: const Text('Port Scan Concurrency'),
                subtitle: Text('${settings.portConcurrency}'),
                trailing: SizedBox(
                  width: 200,
                  child: Slider(
                    value: settings.portConcurrency.toDouble(),
                    min: 50,
                    max: 500,
                    divisions: 9,
                    label: '${settings.portConcurrency}',
                    onChanged: (v) => settings.setPortConcurrency(v.round()),
                  ),
                ),
              ),

              _sectionHeader(context, 'Notifications'),
              SwitchListTile(
                title: const Text('Notify on New Devices'),
                subtitle: const Text('Get alerted when unknown devices join your network'),
                value: settings.notifyNewDevices,
                onChanged: settings.setNotifyNewDevices,
              ),

              _sectionHeader(context, 'About'),
              const ListTile(
                title: Text('OpenFing'),
                subtitle: Text('v0.1.0 • Open-source network scanner'),
              ),
              const ListTile(
                title: Text('License'),
                subtitle: Text('MIT License'),
              ),
            ],
          );
        },
      ),
    );
  }

  Widget _sectionHeader(BuildContext context, String title) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 24, 16, 8),
      child: Text(
        title,
        style: TextStyle(
          color: Theme.of(context).colorScheme.primary,
          fontWeight: FontWeight.bold,
          fontSize: 13,
        ),
      ),
    );
  }
}
