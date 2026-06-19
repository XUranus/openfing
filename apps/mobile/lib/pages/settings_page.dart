import 'package:flutter/material.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  String _theme = 'system';
  bool _autoScan = false;
  bool _notifyNewDevices = true;
  int _scanTimeout = 5000;
  int _portConcurrency = 200;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: ListView(
        children: [
          _sectionHeader('Appearance'),
          ListTile(
            title: const Text('Theme'),
            trailing: DropdownButton<String>(
              value: _theme,
              items: const [
                DropdownMenuItem(value: 'system', child: Text('System')),
                DropdownMenuItem(value: 'light', child: Text('Light')),
                DropdownMenuItem(value: 'dark', child: Text('Dark')),
              ],
              onChanged: (v) => setState(() => _theme = v ?? 'system'),
            ),
          ),

          _sectionHeader('Scanning'),
          SwitchListTile(
            title: const Text('Auto Scan on Start'),
            value: _autoScan,
            onChanged: (v) => setState(() => _autoScan = v),
          ),
          ListTile(
            title: const Text('Scan Timeout'),
            subtitle: Text('$_scanTimeout ms'),
            trailing: SizedBox(
              width: 200,
              child: Slider(
                value: _scanTimeout.toDouble(),
                min: 1000,
                max: 15000,
                divisions: 14,
                label: '$_scanTimeout ms',
                onChanged: (v) => setState(() => _scanTimeout = v.round()),
              ),
            ),
          ),
          ListTile(
            title: const Text('Port Scan Concurrency'),
            subtitle: Text('$_portConcurrency'),
            trailing: SizedBox(
              width: 200,
              child: Slider(
                value: _portConcurrency.toDouble(),
                min: 50,
                max: 500,
                divisions: 9,
                label: '$_portConcurrency',
                onChanged: (v) => setState(() => _portConcurrency = v.round()),
              ),
            ),
          ),

          _sectionHeader('Notifications'),
          SwitchListTile(
            title: const Text('Notify on New Devices'),
            subtitle: const Text('Get alerted when unknown devices join your network'),
            value: _notifyNewDevices,
            onChanged: (v) => setState(() => _notifyNewDevices = v),
          ),

          _sectionHeader('About'),
          const ListTile(
            title: Text('OpenFing'),
            subtitle: Text('v0.1.0 • Open-source network scanner'),
          ),
          const ListTile(
            title: Text('License'),
            subtitle: Text('MIT License'),
          ),
        ],
      ),
    );
  }

  Widget _sectionHeader(String title) {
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
