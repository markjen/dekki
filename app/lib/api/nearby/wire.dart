import 'dart:typed_data';

import '../gen/dekki/nearby/v1/envelope.pb.dart';
import 'frame.dart';

/// Serialize an envelope and prefix its frame length.
Uint8List encodeNearbyEnvelope(Envelope envelope) {
  _requireBody(envelope);
  return encodeNearbyFrame(envelope.writeToBuffer());
}

/// Read one protobuf envelope from a stream prefix, or null if incomplete.
({Envelope envelope, Uint8List remainder})? decodeNearbyEnvelope(
  Uint8List input,
) {
  final frame = decodeNearbyFrame(input);
  if (frame == null) return null;
  final envelope = Envelope.fromBuffer(frame.payload);
  _requireBody(envelope);
  return (envelope: envelope, remainder: frame.remainder);
}

void _requireBody(Envelope envelope) {
  if (envelope.whichBody() == Envelope_Body.notSet) {
    throw const FormatException('Missing Nearby envelope body');
  }
}
