import 'dart:typed_data';

import 'reassembly.dart';

enum _State { awaitHello, awaitAck, sendAck, ready }

const _maxVersion = 0xffffffff;

/// Inbound Nearby session state. Create only after authenticated pairing.
/// A protocol error requires the transport to close and discard this state.
final class NearbySession<K extends Object> {
  /// Start a host session waiting for a client's Hello.
  NearbySession.host(Iterable<int> supported)
    : _versions = Set.of(supported),
      _state = _State.awaitHello;

  /// Start a client session after sending the offered versions.
  NearbySession.client(Iterable<int> offered)
    : _versions = Set.of(offered),
      _state = _State.awaitAck;

  final Set<int> _versions;
  final _inbound = NearbyReassembler<K>();
  _State _state;
  int? _selected;

  /// The agreed version after the handshake completes.
  int? get version => _state == _State.ready ? _selected : null;

  /// Select the highest common version to send in the acknowledgement.
  int acceptHello(Iterable<int> offered) {
    _require(_State.awaitHello);
    var selected = 0;
    for (final version in offered) {
      if (version > selected &&
          version <= _maxVersion &&
          _versions.contains(version)) {
        selected = version;
      }
    }
    if (selected == 0) {
      throw const FormatException('No common Nearby version');
    }
    _selected = selected;
    _state = _State.sendAck;
    return selected;
  }

  /// Mark the host acknowledgement as sent.
  void ackSent() {
    _require(_State.sendAck);
    _state = _State.ready;
  }

  /// Accept the version selected by the host.
  void acceptAck(int selected) {
    _require(_State.awaitAck);
    final offered = _versions.contains(selected);
    if (selected <= 0 || selected > _maxVersion || !offered) {
      throw const FormatException('Unsupported Nearby version');
    }
    _selected = selected;
    _state = _State.ready;
  }

  /// Accept an application chunk once negotiation succeeds.
  /// The key includes the message kind and correlation ID.
  Uint8List? receiveChunk({
    required K key,
    required int index,
    required bool isFinal,
    required Uint8List payload,
  }) {
    _require(_State.ready);
    return _inbound.push(
      key: key,
      index: index,
      isFinal: isFinal,
      payload: payload,
    );
  }

  void _require(_State expected) {
    if (_state != expected) {
      throw const FormatException('Unexpected Nearby protocol message');
    }
  }
}
