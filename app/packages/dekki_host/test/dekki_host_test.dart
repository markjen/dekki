/// Unit tests for the embedded host plugin, against the Linux `cdylib`.
/// Run from `app/packages/dekki_host` with the library built first:
///
/// ```sh
/// cargo build --release -p dekki-ffi
/// DEKKI_FFI_LIB=../../../target/release/libdekki_ffi.so flutter test
/// ```
///
/// The mobile-native workflow does exactly this on Linux (and the
/// macOS `cdylib` on macOS). The on-device shape — a host started from
/// the app with a second client — is covered by
/// `app/integration_test/embedded_host_test.dart`.
library;

import 'dart:io' show Directory, Platform;

import 'package:dekki_host/dekki_host.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  late DekkiHostBindings bindings;

  setUpAll(() {
    final lib = Platform.environment['DEKKI_FFI_LIB'];
    if (lib == null || lib.isEmpty) {
      fail(
        'Set DEKKI_FFI_LIB to the built libdekki_ffi (see the header of '
        'this file).',
      );
    }
    bindings = DekkiHostBindings.openFromPath(lib);
  });

  test(
    'start/stop lifecycle reports status, port, fingerprint, code',
    () async {
      final dir = Directory.systemTemp.createTempSync('dekki_host_test_');
      addTearDown(() {
        if (dir.existsSync()) {
          dir.deleteSync(recursive: true);
        }
      });
      final host = DekkiHost(bindings: bindings);
      final events = <HostStatusEvent>[];
      final session = await host.start(
        dataDir: dir.path,
        address: '127.0.0.1:0',
      );
      session.status.listen(events.add);
      expect(session.port, greaterThan(0));
      expect(session.fingerprint, matches(RegExp(r'^[0-9a-f]{64}$')));
      expect(session.localCode, isNotEmpty);
      await session.stop();
      expect(
        events.map((event) => event.status),
        containsAllInOrder(<HostStatus>[
          HostStatus.started,
          HostStatus.stopped,
        ]),
      );
    },
  );

  test('start rejects a bad address', () async {
    final dir = Directory.systemTemp.createTempSync('dekki_host_test_');
    addTearDown(() {
      if (dir.existsSync()) {
        dir.deleteSync(recursive: true);
      }
    });
    final host = DekkiHost(bindings: bindings);
    await expectLater(
      host.start(dataDir: dir.path, address: 'not-an-address'),
      throwsA(
        isA<DekkiHostException>().having((error) => error.code, 'code', -1),
      ),
    );
  });

  test('two hosts coexist on different ports', () async {
    final firstDir = Directory.systemTemp.createTempSync('dekki_host_test_a_');
    final secondDir = Directory.systemTemp.createTempSync('dekki_host_test_b_');
    addTearDown(() {
      for (final dir in <Directory>[firstDir, secondDir]) {
        if (dir.existsSync()) {
          dir.deleteSync(recursive: true);
        }
      }
    });
    final host = DekkiHost(bindings: bindings);
    final first = await host.start(
      dataDir: firstDir.path,
      address: '127.0.0.1:0',
    );
    final second = await host.start(
      dataDir: secondDir.path,
      address: '127.0.0.1:0',
    );
    expect(first.port, isNot(second.port));
    expect(first.fingerprint, isNot(second.fingerprint));
    await first.stop();
    await second.stop();
  });

  test('a restarted host keeps its fingerprint', () async {
    final dir = Directory.systemTemp.createTempSync('dekki_host_test_');
    addTearDown(() {
      if (dir.existsSync()) {
        dir.deleteSync(recursive: true);
      }
    });
    final host = DekkiHost(bindings: bindings);
    final first = await host.start(dataDir: dir.path, address: '127.0.0.1:0');
    final fingerprint = first.fingerprint;
    await first.stop();
    final second = await host.start(dataDir: dir.path, address: '127.0.0.1:0');
    expect(second.fingerprint, fingerprint);
    expect(second.localCode, first.localCode);
    await second.stop();
  });
}
