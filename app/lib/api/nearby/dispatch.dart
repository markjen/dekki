import 'dart:typed_data';

import 'package:fixnum/fixnum.dart';

import '../gen/dekki/nearby/v1/envelope.pb.dart';
import 'session.dart';

/// A control reply or a complete inbound message.
typedef NearbyDispatch = ({Envelope? reply, Envelope? delivery});

/// Routes decoded envelopes on a connection that has completed pairing.
/// A protocol error requires the transport to close the connection.
final class NearbyWireSession {
  NearbyWireSession.host(Iterable<int> versions)
    : _host = true,
      _session = NearbySession.host(versions);

  NearbyWireSession.client(Iterable<int> versions)
    : _host = false,
      _session = NearbySession.client(versions);

  final bool _host;
  final NearbySession<(Int64, ChunkKind)> _session;
  String _method = '';

  /// Mark the host acknowledgement as sent before receiving RPC traffic.
  void ackSent() => _session.ackSent();

  /// Dispatch one decoded envelope. A delivered chunk contains the full payload.
  NearbyDispatch receive(Envelope envelope) {
    switch (envelope.whichBody()) {
      case Envelope_Body.hello:
        final version = _session.acceptHello(envelope.hello.versions);
        return (
          reply: Envelope(helloAck: HelloAck(version: version)),
          delivery: null,
        );
      case Envelope_Body.helloAck:
        _session.acceptAck(envelope.helloAck.version);
        return (reply: null, delivery: null);
      case Envelope_Body.chunk:
        return (reply: null, delivery: _receiveChunk(envelope.chunk));
      case Envelope_Body.ping:
        _requireKeepalive(envelope.ping.nonce);
        return (
          reply: Envelope(pong: Pong(nonce: envelope.ping.nonce)),
          delivery: null,
        );
      case Envelope_Body.pong:
        _requireKeepalive(envelope.pong.nonce);
        return (reply: null, delivery: envelope);
      case Envelope_Body.connectionError:
        final code = envelope.connectionError.code;
        if (code < 1 || code > 16) {
          throw const FormatException('Invalid Nearby connection error code');
        }
        return (reply: null, delivery: envelope);
      case Envelope_Body.notSet:
        throw const FormatException('Missing Nearby envelope body');
    }
  }

  Envelope? _receiveChunk(Chunk chunk) {
    final request = chunk.kind == ChunkKind.CHUNK_KIND_REQUEST;
    final needsMethod = request && chunk.index == 0;
    final hasMethod = chunk.method.isNotEmpty;
    if (chunk.correlationId == Int64.ZERO ||
        chunk.kind == ChunkKind.CHUNK_KIND_UNSPECIFIED ||
        request != _host ||
        needsMethod != hasMethod) {
      throw const FormatException('Invalid Nearby application chunk');
    }
    final payload = _session.receiveChunk(
      key: (chunk.correlationId, chunk.kind),
      index: chunk.index,
      isFinal: chunk.finalChunk,
      payload: Uint8List.fromList(chunk.payload),
    );
    if (chunk.index == 0) _method = chunk.method;
    if (payload == null) return null;
    final method = _method;
    _method = '';
    return Envelope(
      chunk: Chunk(
        correlationId: chunk.correlationId,
        kind: chunk.kind,
        finalChunk: true,
        method: method,
        payload: payload,
      ),
    );
  }

  void _requireKeepalive(Int64 nonce) {
    if (_session.version == null || nonce == Int64.ZERO) {
      throw const FormatException('Unexpected Nearby keepalive');
    }
  }
}
