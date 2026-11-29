import 'dart:io';
import 'dart:typed_data';

import 'package:dekki/api/gen/dekki/nearby/v1/envelope.pb.dart';
import 'package:dekki/api/nearby/wire.dart';
import 'package:flutter_test/flutter_test.dart';

const _helloVector = '../crates/host/src/envelope/vectors/hello-v1.bin';

void main() {
  test('round trips the shared version-one hello', () {
    final golden = File(_helloVector).readAsBytesSync();
    final envelope = Envelope(hello: Hello(versions: [1]));
    expect(encodeNearbyEnvelope(envelope), golden);
    final decoded = decodeNearbyEnvelope(golden)!;
    expect(decoded.envelope, envelope);
    expect(decoded.remainder, isEmpty);
    final truncated = Uint8List.sublistView(golden, 0, golden.length - 1);
    expect(decodeNearbyEnvelope(truncated), isNull);
  });

  test('refuses an envelope without a body', () {
    expect(() => encodeNearbyEnvelope(Envelope()), throwsFormatException);
  });
}
