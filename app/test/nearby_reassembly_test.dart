import 'dart:typed_data';

import 'package:dekki/api/nearby/frame.dart';
import 'package:dekki/api/nearby/reassembly.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('reassembles a message and permits an empty unary payload', () {
    final input = NearbyReassembler<(int, String)>();
    const key = (1, 'request');
    expect(
      input.push(
        key: key,
        index: 0,
        isFinal: false,
        payload: Uint8List.fromList([1, 2]),
      ),
      isNull,
    );
    expect(
      input.push(
        key: key,
        index: 1,
        isFinal: true,
        payload: Uint8List.fromList([3]),
      ),
      [1, 2, 3],
    );
    expect(
      input.push(key: key, index: 0, isFinal: true, payload: Uint8List(0)),
      isEmpty,
    );
  });

  test('rejects interleaving and clears the partial message', () {
    final input = NearbyReassembler<int>();
    final chunk = Uint8List.fromList([1]);
    input.push(key: 1, index: 0, isFinal: false, payload: chunk);
    expect(
      () => input.push(key: 2, index: 1, isFinal: true, payload: chunk),
      throwsFormatException,
    );
    expect(input.push(key: 2, index: 0, isFinal: true, payload: chunk), [1]);
  });

  test('rejects a chunk that exceeds the accumulated byte limit', () {
    final input = NearbyReassembler<int>();
    final chunk = Uint8List(maxNearbyFrameBytes);
    const count = maxNearbyMessageBytes ~/ maxNearbyFrameBytes;
    for (var index = 0; index < count; index++) {
      input.push(key: 1, index: index, isFinal: false, payload: chunk);
    }
    expect(
      () => input.push(key: 1, index: count, isFinal: true, payload: chunk),
      throwsFormatException,
    );
  });
}
