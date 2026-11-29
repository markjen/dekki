import 'dart:typed_data';

import 'frame.dart';

/// Maximum logical payload after reassembly.
const maxNearbyMessageBytes = 1024 * 1024;

/// Accumulates one logical message in one direction of a Nearby connection.
/// The key must include its correlation ID and message kind.
final class NearbyReassembler<K extends Object> {
  ({K key, int nextIndex, BytesBuilder bytes})? _partial;

  /// Returns the complete message, or null if another chunk is needed.
  /// Invalid chunks discard partial data and require the transport to close.
  Uint8List? push({
    required K key,
    required int index,
    required bool isFinal,
    required Uint8List payload,
  }) {
    final partial = _partial;
    _partial = null;
    final expectedIndex = partial?.nextIndex ?? 0;
    if (index != expectedIndex || (partial != null && partial.key != key)) {
      throw const FormatException('Unexpected Nearby chunk');
    }
    if (payload.isEmpty && !(isFinal && index == 0)) {
      throw const FormatException('Empty Nearby chunk');
    }
    final bytes = partial?.bytes ?? BytesBuilder();
    if (payload.length > maxNearbyFrameBytes ||
        payload.length > maxNearbyMessageBytes - bytes.length) {
      throw const FormatException('Nearby message exceeds the byte limit');
    }
    bytes.add(payload);
    if (isFinal) return bytes.takeBytes();
    _partial = (key: key, nextIndex: index + 1, bytes: bytes);
    return null;
  }
}
