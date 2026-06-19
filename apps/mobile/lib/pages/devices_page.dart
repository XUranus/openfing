import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';
import '../providers/scan_provider.dart';

class DevicesPage extends StatefulWidget {
  const DevicesPage({super.key});

  @override
  State<DevicesPage> createState() => _DevicesPageState();
}

class _DevicesPageState extends State<DevicesPage> {
  String _searchQuery = '';

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Devices'),
        actions: [
          Consumer<ScanProvider>(
            builder: (context, scan, _) => IconButton(
              icon: scan.scanning
                  ? const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.radar),
              onPressed: scan.scanning ? null : scan.startScan,
            ),
          ),
        ],
      ),
      body: Consumer<ScanProvider>(
        builder: (context, scan, _) {
          final filtered = scan.devices.where((d) {
            final q = _searchQuery.toLowerCase();
            return d.ip.contains(q) ||
                (d.hostname?.toLowerCase().contains(q) ?? false) ||
                (d.vendor?.toLowerCase().contains(q) ?? false);
          }).toList();

          return Column(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: SearchBar(
                  hintText: 'Search devices...',
                  leading: const Icon(Icons.search),
                  onChanged: (v) => setState(() => _searchQuery = v),
                ),
              ),
              if (scan.error != null)
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: Text(scan.error!, style: const TextStyle(color: Colors.red, fontSize: 13)),
                ),
              Expanded(
                child: filtered.isEmpty
                    ? Center(
                        child: Text(
                          scan.scanning ? 'Scanning...' : 'No devices found',
                          style: TextStyle(color: Colors.grey[500]),
                        ),
                      )
                    : ListView.builder(
                        itemCount: filtered.length,
                        itemBuilder: (ctx, i) {
                          final d = filtered[i];
                          return Card(
                            margin: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
                            child: ListTile(
                              leading: CircleAvatar(
                                backgroundColor: Theme.of(context).colorScheme.primaryContainer,
                                child: Icon(_getIcon(d.deviceType), size: 20),
                              ),
                              title: Text(d.hostname ?? d.ip),
                              subtitle: Text([
                                d.ip,
                                if (d.mac != null) d.mac!,
                                if (d.vendor != null) d.vendor!,
                              ].join(' • ')),
                              trailing: d.rttMs != null
                                  ? Text('${d.rttMs!.toStringAsFixed(1)}ms',
                                      style: TextStyle(color: Colors.grey[500], fontSize: 12))
                                  : null,
                              onTap: () => context.push('/devices/${d.ip}'),
                            ),
                          );
                        },
                      ),
              ),
            ],
          );
        },
      ),
    );
  }

  IconData _getIcon(String type) {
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
