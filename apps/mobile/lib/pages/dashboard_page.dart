import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';
import '../providers/scan_provider.dart';

class DashboardPage extends StatefulWidget {
  const DashboardPage({super.key});

  @override
  State<DashboardPage> createState() => _DashboardPageState();
}

class _DashboardPageState extends State<DashboardPage> {
  @override
  void initState() {
    super.initState();
    // Load interfaces on first build
    WidgetsBinding.instance.addPostFrameCallback((_) {
      context.read<ScanProvider>().loadInterfaces();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('OpenFing')),
      body: Consumer<ScanProvider>(
        builder: (context, scan, _) {
          return ListView(
            padding: const EdgeInsets.all(16),
            children: [
              // Stats cards
              Row(
                children: [
                  Expanded(child: _StatCard('Total Devices', '${scan.devices.length}', Icons.devices, Colors.blue)),
                  const SizedBox(width: 12),
                  Expanded(child: _StatCard('Online', '${scan.onlineDevices.length}', Icons.wifi, Colors.green)),
                ],
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(child: _StatCard('Unknown', '${scan.unknownDevices.length}', Icons.help_outline, Colors.orange)),
                  const SizedBox(width: 12),
                  Expanded(child: _StatCard('Gateways', '${scan.gateways.length}', Icons.router, Colors.purple)),
                ],
              ),
              const SizedBox(height: 24),

              // Interface selector
              if (scan.interfaces.length > 1) ...[
                DropdownButtonFormField<Map<String, dynamic>>(
                  value: scan.selectedInterface,
                  decoration: const InputDecoration(
                    labelText: 'Network Interface',
                    border: OutlineInputBorder(),
                    contentPadding: EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                  ),
                  items: scan.interfaces.map((iface) {
                    final name = iface['name'] as String? ?? 'unknown';
                    final ip = iface['ip'] as String? ?? '';
                    return DropdownMenuItem(
                      value: iface,
                      child: Text('$name ($ip)', style: const TextStyle(fontSize: 13)),
                    );
                  }).toList(),
                  onChanged: (iface) {
                    if (iface != null) scan.selectInterface(iface);
                  },
                ),
                const SizedBox(height: 16),
              ],

              // Error banner
              if (scan.error != null) ...[
                Container(
                  padding: const EdgeInsets.all(12),
                  decoration: BoxDecoration(
                    color: Colors.red.withOpacity(0.1),
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: Colors.red.withOpacity(0.3)),
                  ),
                  child: Row(
                    children: [
                      const Icon(Icons.error_outline, color: Colors.red, size: 16),
                      const SizedBox(width: 8),
                      Expanded(child: Text(scan.error!, style: const TextStyle(color: Colors.red, fontSize: 13))),
                      IconButton(
                        icon: const Icon(Icons.close, size: 16),
                        onPressed: scan.clearError,
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 16),
              ],

              // Scan button
              FilledButton.icon(
                onPressed: scan.scanning ? null : scan.startScan,
                icon: scan.scanning
                    ? const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
                    : const Icon(Icons.radar),
                label: Text(scan.scanning ? 'Scanning...' : 'Scan Network'),
                style: FilledButton.styleFrom(
                  minimumSize: const Size(double.infinity, 48),
                ),
              ),

              // Last scan time
              if (scan.lastScanTime != null) ...[
                const SizedBox(height: 8),
                Text(
                  'Last scan: ${scan.lastScanTime!.hour.toString().padLeft(2, '0')}:${scan.lastScanTime!.minute.toString().padLeft(2, '0')}',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: Colors.grey[500], fontSize: 12),
                ),
              ],
              const SizedBox(height: 24),

              // Device list
              if (scan.devices.isNotEmpty) ...[
                Text('Devices', style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                ...scan.devices.take(10).map((d) => Card(
                  child: ListTile(
                    leading: Icon(_getDeviceIcon(d.deviceType), color: Theme.of(context).colorScheme.primary),
                    title: Text(d.hostname ?? d.ip),
                    subtitle: Text('${d.ip}${d.vendor != null ? ' • ${d.vendor}' : ''}'),
                    trailing: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                      decoration: BoxDecoration(
                        color: d.status == 'online' ? Colors.green.withOpacity(0.15) : Colors.red.withOpacity(0.15),
                        borderRadius: BorderRadius.circular(4),
                      ),
                      child: Text(d.status, style: TextStyle(
                        color: d.status == 'online' ? Colors.green : Colors.red,
                        fontSize: 12,
                      )),
                    ),
                    onTap: () => context.push('/devices/${d.ip}'),
                  ),
                )),
              ] else if (!scan.scanning) ...[
                Center(
                  child: Padding(
                    padding: const EdgeInsets.all(48),
                    child: Column(
                      children: [
                        Icon(Icons.wifi_find, size: 64, color: Colors.grey[600]),
                        const SizedBox(height: 16),
                        Text('Tap "Scan Network" to discover devices',
                          style: TextStyle(color: Colors.grey[500]),
                          textAlign: TextAlign.center,
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          );
        },
      ),
    );
  }

  IconData _getDeviceIcon(String type) {
    switch (type) {
      case 'router': return Icons.router;
      case 'desktop':
      case 'laptop': return Icons.computer;
      case 'smartphone':
      case 'tablet': return Icons.phone_android;
      case 'smarttv': return Icons.tv;
      case 'printer': return Icons.print;
      case 'camera': return Icons.videocam;
      case 'gameconsole': return Icons.gamepad;
      case 'server': return Icons.dns;
      case 'iot': return Icons.memory;
      default: return Icons.device_unknown;
    }
  }
}

class _StatCard extends StatelessWidget {
  final String label;
  final String value;
  final IconData icon;
  final Color color;

  const _StatCard(this.label, this.value, this.icon, this.color);

  @override
  Widget build(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Row(
          children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                color: color.withOpacity(0.15),
                borderRadius: BorderRadius.circular(8),
              ),
              child: Icon(icon, color: color, size: 20),
            ),
            const SizedBox(width: 12),
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(value, style: const TextStyle(fontSize: 24, fontWeight: FontWeight.bold)),
                Text(label, style: TextStyle(fontSize: 12, color: Colors.grey[500])),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
