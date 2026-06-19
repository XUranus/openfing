import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../models/device.dart';
import '../providers/scan_provider.dart';

class SpeedTestPage extends StatefulWidget {
  const SpeedTestPage({super.key});

  @override
  State<SpeedTestPage> createState() => _SpeedTestPageState();
}

class _SpeedTestPageState extends State<SpeedTestPage> {
  SpeedTestResult? _result;
  bool _testing = false;

  Future<void> _runTest() async {
    setState(() {
      _testing = true;
      _result = null;
    });
    try {
      final scan = context.read<ScanProvider>();
      final result = await scan.speedTest();
      setState(() => _result = result);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Test failed: $e')),
        );
      }
    } finally {
      setState(() => _testing = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Speed Test')),
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              // Big button
              GestureDetector(
                onTap: _testing ? null : _runTest,
                child: Container(
                  width: 160,
                  height: 160,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: Theme.of(context).colorScheme.primary,
                    boxShadow: [
                      BoxShadow(
                        color: Theme.of(context).colorScheme.primary.withOpacity(0.3),
                        blurRadius: 30,
                        spreadRadius: _testing ? 10 : 0,
                      ),
                    ],
                  ),
                  child: _testing
                      ? const CircularProgressIndicator(color: Colors.white)
                      : Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            Icon(Icons.speed, size: 40, color: Theme.of(context).colorScheme.onPrimary),
                            const SizedBox(height: 4),
                            Text('Start', style: TextStyle(
                              color: Theme.of(context).colorScheme.onPrimary,
                              fontWeight: FontWeight.bold,
                            )),
                          ],
                        ),
                ),
              ),
              const SizedBox(height: 48),

              // Results
              if (_result != null) ...[
                Row(
                  children: [
                    Expanded(child: _resultCard('Download', '${_result!.downloadMbps.toStringAsFixed(1)} Mbps', Icons.arrow_downward, Colors.green)),
                    const SizedBox(width: 12),
                    Expanded(child: _resultCard('Upload', '${_result!.uploadMbps.toStringAsFixed(1)} Mbps', Icons.arrow_upward, Theme.of(context).colorScheme.primary)),
                  ],
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(child: _resultCard('Ping', '${_result!.pingMs.toStringAsFixed(1)} ms', Icons.timer, Colors.orange)),
                    const SizedBox(width: 12),
                    Expanded(child: _resultCard('Jitter', '${_result!.jitterMs.toStringAsFixed(1)} ms', Icons.show_chart, Colors.purple)),
                  ],
                ),
                const SizedBox(height: 16),
                Text('Server: ${_result!.server}', style: TextStyle(color: Colors.grey[500], fontSize: 12)),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _resultCard(String label, String value, IconData icon, Color color) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          children: [
            Icon(icon, color: color, size: 24),
            const SizedBox(height: 8),
            Text(value, style: const TextStyle(fontSize: 24, fontWeight: FontWeight.bold)),
            Text(label, style: TextStyle(color: Colors.grey[500], fontSize: 12)),
          ],
        ),
      ),
    );
  }
}
