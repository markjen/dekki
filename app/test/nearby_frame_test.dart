import 'dart:io';
import 'dart:typed_data';

import 'package:dekki/api/nearby/frame.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('round trips the shared frame and leaves trailing bytes', () {
    final frame = File(
      '../crates/host/src/envelope/vectors/three-byte-frame.bin',
    ).readAsBytesSync();
    expect(encodeNearbyFrame(Uint8List.fromList([8, 150, 1])), frame);
    for (var end = 0; end < frame.length; end++) {
      expect(decodeNearbyFrame(Uint8List.sublistView(frame, 0, end)), isNull);
    }
    final stream = Uint8List.fromList([...frame, ...frame]);
    final decoded = decodeNearbyFrame(stream)!;
    expect(decoded.payload, [8, 150, 1]);
    expect(decoded.remainder, frame);
  });

  test('rejects invalid lengths before reading a body', () {
    expect(() => decodeNearbyFrame(Uint8List(4)), throwsFormatException);
    expect(
      () => decodeNearbyFrame(Uint8List.fromList([0, 1, 0, 1])),
      throwsFormatException,
    );
    final payload = Uint8List(maxNearbyFrameBytes);
    expect(decodeNearbyFrame(encodeNearbyFrame(payload))!.payload, payload);
    expect(
      () => encodeNearbyFrame(Uint8List(maxNearbyFrameBytes + 1)),
      throwsFormatException,
    );
  });
}
