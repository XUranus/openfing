import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import '../services/scanner_service.dart';

class DashboardPage extends StatefulWidget {
  const DashboardPage({super.key});

  @override
  State<DashboardPage> createState() => _DashboardPageState();
}

class _DashboardPageState extends State<DashboardPage> {
  final _scanner = ScannerService();
  List<Device> _devices = [];
  bool _scanning = false;

  Future<void> _startScan() async {
    setState(() => _scanning = true);
    try {
      final devices = await _scanner.scanNetwork();
      setState(() => _devices = devices);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Scan failed: $e')),
        );
      }
    } finally {
      setState(() => _scanning = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final online = _devices.where((d) => d.status == 'online').length;

    return Scaffold(
      appBar: AppBar(title: const Text('OpenFing')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          // Stats cards
          Row(
            children: [
              Expanded(child: _StatCard('Total Devices', '${_devices.length}', Icons.devices, Colors.blue)),
              const SizedBox(width: 12),
              Expanded(child: _StatCard('Online', '$online', Icons.wifi, Colors.green)),
            ],
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(child: _StatCard('Unknown', '${_devices.where((d) => d.vendor == null).length}', Icons.help_outline, Colors.orange)),
              const SizedBox(width: 12),
              Expanded(child: _StatCard('Gateways', '${_devices.where((d) => d.isGateway).length}', Icons.router, Colors.purple)),
            ],
          ),
          const SizedBox(height: 24),

          // Scan button
          FilledButton.icon(
            onPressed: _scanning ? null : _startScan,
            icon: _scanning
                ? const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
                : const Icon(Icons.radar),
            label: Text(_scanning ? 'Scanning...' : 'Scan Network'),
            style: FilledButton.styleFrom(
              minimumSize: const Size(double.infinity, 48),
            ),
          ),
          const SizedBox(height: 24),

          // Device list
          if (_devices.isNotEmpty) ...[
            Text('Devices', style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 8),
            ..._devices.take(10).map((d) => Card(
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
          ] else if (!_scanning) ...[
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
