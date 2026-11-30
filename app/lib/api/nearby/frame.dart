import 'dart:typed_data';

/// Maximum envelope size, excluding the four-byte length prefix.
const maxNearbyFrameBytes = 64 * 1024;
const _prefixBytes = 4;

/// Prefixes a serialized envelope with its four-byte big-endian length.
Uint8List encodeNearbyFrame(Uint8List payload) {
  final length = payload.length;
  _checkLength(length);
  final frame = Uint8List(_prefixBytes + length);
  ByteData.sublistView(frame).setUint32(0, length);
  frame.setRange(_prefixBytes, frame.length, payload);
  return frame;
}

/// Borrows the envelope and remainder from a complete stream frame.
///
/// Returns null when more bytes are needed. A message transport must also
/// reject incomplete frames and require an empty remainder.
({Uint8List payload, Uint8List remainder})? decodeNearbyFrame(Uint8List input) {
  if (input.length < _prefixBytes) return null;
  final length = ByteData.sublistView(input).getUint32(0);
  _checkLength(length);
  final end = _prefixBytes + length;
  if (input.length < end) return null;
  return (
    payload: Uint8List.sublistView(input, _prefixBytes, end),
    remainder: Uint8List.sublistView(input, end),
  );
}

void _checkLength(int length) {
  if (length < 1 || length > maxNearbyFrameBytes) {
    throw const FormatException('Invalid Nearby envelope length');
  }
}
