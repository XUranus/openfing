import 'package:flutter/material.dart';
import '../services/scanner_service.dart';

class DeviceDetailPage extends StatefulWidget {
  final String ip;
  const DeviceDetailPage({super.key, required this.ip});

  @override
  State<DeviceDetailPage> createState() => _DeviceDetailPageState();
}

class _DeviceDetailPageState extends State<DeviceDetailPage> {
  final _scanner = ScannerService();
  Device? _device;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _loadDevice();
  }

  Future<void> _loadDevice() async {
    setState(() => _loading = true);
    try {
      final device = await _scanner.scanHost(widget.ip);
      setState(() => _device = device);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Failed: $e')),
        );
      }
    } finally {
      setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_loading) {
      return Scaffold(
        appBar: AppBar(title: Text(widget.ip)),
        body: const Center(child: CircularProgressIndicator()),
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
          IconButton(icon: const Icon(Icons.refresh), onPressed: _loadDevice),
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
