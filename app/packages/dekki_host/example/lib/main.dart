import 'dart:io';

import 'package:dekki_host/dekki_host.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  runApp(const MyApp());
}

/// Minimal demo: start the embedded host, show its port, fingerprint,
/// and local code, and stop it again. The host key lives in a temp
/// directory here, so each launch gets a fresh fingerprint.
class MyApp extends StatefulWidget {
  const MyApp({super.key});

  @override
  State<MyApp> createState() => _MyAppState();
}

class _MyAppState extends State<MyApp> {
  HostSession? _session;
  String _status = 'Host not started.';

  Future<void> _start() async {
    final dir = await Directory.systemTemp.createTemp('dekki_host_example');
    try {
      final session = await DekkiHost().start(dataDir: dir.path);
      setState(() {
        _session = session;
        _status =
            'Hosting on port ${session.port}\n'
            'Fingerprint: ${session.fingerprint}\n'
            'Local code: ${session.localCode}';
      });
    } on DekkiHostException catch (e) {
      setState(() => _status = 'Failed to start: $e');
    }
  }

  Future<void> _stop() async {
    await _session?.stop();
    setState(() {
      _session = null;
      _status = 'Host stopped.';
    });
  }

  @override
  Widget build(BuildContext context) {
    final running = _session != null;
    return MaterialApp(
      home: Scaffold(
        appBar: AppBar(title: const Text('dekki_host example')),
        body: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(_status),
              const SizedBox(height: 16),
              FilledButton(
                onPressed: running ? null : _start,
                child: const Text('Start host'),
              ),
              FilledButton(
                onPressed: running ? _stop : null,
                child: const Text('Stop host'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
