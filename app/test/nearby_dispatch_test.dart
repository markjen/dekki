import 'package:dekki/api/gen/dekki/nearby/v1/envelope.pb.dart';
import 'package:dekki/api/nearby/dispatch.dart';
import 'package:fixnum/fixnum.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('dispatches a complete request after acknowledging the handshake', () {
    final host = NearbyWireSession.host([1]);
    final client = NearbyWireSession.client([1]);
    final id = Int64(7);
    Envelope request(int index, bool finalChunk, String method, int value) {
      return Envelope(
        chunk: Chunk(
          correlationId: id,
          kind: ChunkKind.CHUNK_KIND_REQUEST,
          index: index,
          finalChunk: finalChunk,
          method: method,
          payload: [value],
        ),
      );
    }

    final first = request(0, false, 'ApplyCommand', 1);
    expect(() => host.receive(first), throwsFormatException);
    final hello = Envelope(hello: Hello(versions: [1]));
    final acknowledgement = host.receive(hello).reply!;
    expect(() => host.receive(first), throwsFormatException);
    host.ackSent();
    client.receive(acknowledgement);
    expect(host.receive(first).delivery, isNull);
    final received = host.receive(request(1, true, '', 2)).delivery!.chunk;
    expect(received.method, 'ApplyCommand');
    expect(received.correlationId, id);
    expect(received.payload, [1, 2]);
    final ping = Envelope(ping: Ping(nonce: id));
    expect(host.receive(ping).reply!.pong.nonce, id);
    expect(() => client.receive(first), throwsFormatException);
  });
}
