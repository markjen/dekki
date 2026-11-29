import 'dart:typed_data';

import 'package:dekki/api/nearby/session.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('waits for acknowledgement before accepting application traffic', () {
    final host = NearbySession<int>.host([2, 1, 4]);
    final client = NearbySession<int>.client([3, 2, 1]);
    final payload = Uint8List.fromList([1, 2]);
    Uint8List? receive() =>
        host.receiveChunk(key: 1, index: 0, isFinal: true, payload: payload);

    expect(receive, throwsFormatException);
    final selected = host.acceptHello([3, 2, 1]);
    expect(selected, 2);
    expect(receive, throwsFormatException);
    host.ackSent();
    client.acceptAck(selected);
    expect(host.version, 2);
    expect(client.version, 2);
    expect(receive(), payload);
    expect(() => host.acceptHello([2]), throwsFormatException);
  });

  test('rejects wrong-role messages and unsupported versions', () {
    final host = NearbySession<int>.host([0, 1]);
    final client = NearbySession<int>.client([1]);
    expect(() => host.acceptAck(1), throwsFormatException);
    expect(() => host.acceptHello([0, 2]), throwsFormatException);
    expect(() => client.acceptHello([1]), throwsFormatException);
    expect(() => client.acceptAck(2), throwsFormatException);
    expect(host.version, isNull);
    expect(client.version, isNull);
  });
}
