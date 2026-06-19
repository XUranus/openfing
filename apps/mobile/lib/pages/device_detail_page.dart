import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../models/device.dart';
import '../providers/scan_provider.dart';

class DeviceDetailPage extends StatefulWidget {
  final String ip;
  const DeviceDetailPage({super.key, required this.ip});

  @override
  State<DeviceDetailPage> createState() => _DeviceDetailPageState();
}

class _DeviceDetailPageState extends State<DeviceDetailPage> {
  Device? _device;
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    // Check if device is already in the shared list
    final scan = context.read<ScanProvider>();
    final existing = scan.devices.where((d) => d.ip == widget.ip).firstOrNull;
    if (existing != null) {
      _device = existing;
    }
    _doScan();
  }

  Future<void> _doScan() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final scan = context.read<ScanProvider>();
      final device = await scan.scanHost(widget.ip);
      setState(() => _device = device);
    } catch (e) {
      setState(() => _error = 'Failed: $e');
    } finally {
      setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_loading && _device == null) {
      return Scaffold(
        appBar: AppBar(title: Text(widget.ip)),
        body: const Center(child: CircularProgressIndicator()),
      );
    }

    if (_error != null && _device == null) {
      return Scaffold(
        appBar: AppBar(title: Text(widget.ip)),
        body: Center(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              const Icon(Icons.error_outline, size: 48, color: Colors.red),
              const SizedBox(height: 16),
              Text(_error!, style: const TextStyle(color: Colors.red)),
              const SizedBox(height: 16),
              FilledButton(onPressed: _doScan, child: const Text('Retry')),
            ],
          ),
        ),
      );
    }

    final d = _device;
    if (d == null) {
      return Scaffold(
        appBar: AppBar(title: Text(widget.ip)),
        body: const Center(child: Text('Device not found')),
      );
    }

    return Scaffold(
      appBar: AppBar(
        title: Text(d.hostname ?? d.ip),
        actions: [
          if (_loading) const Padding(
            padding: EdgeInsets.all(16),
            child: SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2)),
          ),
          IconButton(icon: const Icon(Icons.refresh), onPressed: _doScan),
        ],
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          // Network info card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(children: [
                    Icon(Icons.wifi, size: 16, color: Theme.of(context).colorScheme.primary),
                    const SizedBox(width: 8),
                    Text('Network', style: Theme.of(context).textTheme.titleSmall),
                  ]),
                  const Divider(),
                  _infoRow('IP Address', d.ip),
                  _infoRow('MAC Address', d.mac ?? 'Unknown'),
                  _infoRow('Hostname', d.hostname ?? 'Unknown'),
                  _infoRow('Status', d.status),
                  if (d.rttMs != null) _infoRow('Latency', '${d.rttMs!.toStringAsFixed(1)} ms'),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),

          // Device info card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(children: [
                    Icon(Icons.info_outline, size: 16, color: Theme.of(context).colorScheme.primary),
                    const SizedBox(width: 8),
                    Text('Device', style: Theme.of(context).textTheme.titleSmall),
                  ]),
                  const Divider(),
                  _infoRow('Vendor', d.vendor ?? 'Unknown'),
                  _infoRow('Type', d.deviceType),
                  if (d.osGuess != null) _infoRow('OS', d.osGuess!),
                  _infoRow('Gateway', d.isGateway ? 'Yes' : 'No'),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),

          // Ports
          if (d.openPorts.isNotEmpty) ...[
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(children: [
                      Icon(Icons.storage, size: 16, color: Theme.of(context).colorScheme.primary),
                      const SizedBox(width: 8),
                      Text('Open Ports (${d.openPorts.length})', style: Theme.of(context).textTheme.titleSmall),
                    ]),
                    const Divider(),
                    ...d.openPorts.map((p) => ListTile(
                      dense: true,
                      title: Text('${p.number}/${p.protocol}'),
                      subtitle: p.service != null ? Text(p.service!) : null,
                      trailing: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                        decoration: BoxDecoration(
                          color: Colors.green.withOpacity(0.15),
                          borderRadius: BorderRadius.circular(4),
                        ),
                        child: Text(p.state, style: const TextStyle(color: Colors.green, fontSize: 11)),
                      ),
                    )),
                  ],
                ),
              ),
            ),
          ],

          // Services
          if (d.services.isNotEmpty) ...[
            const SizedBox(height: 12),
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(children: [
                      Icon(Icons.miscellaneous_services, size: 16, color: Theme.of(context).colorScheme.primary),
                      const SizedBox(width: 8),
                      Text('Services (${d.services.length})', style: Theme.of(context).textTheme.titleSmall),
                    ]),
                    const Divider(),
                    ...d.services.map((s) => ListTile(
                      dense: true,
                      title: Text(s.name),
                      subtitle: Text('${s.port}/${s.protocol}'),
                      trailing: s.version != null ? Text(s.version!, style: TextStyle(color: Colors.grey[500], fontSize: 12)) : null,
                    )),
                  ],
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _infoRow(String label, String value) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        children: [
          SizedBox(width: 100, child: Text(label, style: TextStyle(color: Colors.grey[500], fontSize: 13))),
          Expanded(child: Text(value, style: const TextStyle(fontSize: 14))),
        ],
      ),
    );
  }
}
