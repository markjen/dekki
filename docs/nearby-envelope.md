# Nearby Connections envelope

Nearby carries the unary request and response messages defined by [CardTableService](../api/dekki/card/v1/service.proto). Each payload uses binary protobuf in the [Nearby envelope](../api/dekki/nearby/v1/envelope.proto). The host remains the sole writer under the [local authority model](../spec/LocalAuthority.tla), regardless of which transport carried the command.

## Connection and version

The pairing layer must authenticate the host key against the expected fingerprint established by the [pairing flow](architecture.md#local-wi-fi-and-nearby-devices) before the envelope accepts any credentials or table traffic. The fingerprint comes from the paired key, never from a peer-supplied envelope field. If pairing fails or the fingerprint changes, close the connection and ask the player to pair again.

The client sends `Hello` with its supported nonzero 32-bit envelope versions. The host answers with `HelloAck` selecting the highest mutually supported version. Version 1 is the initial version. A host with no common version sends a connection-level `UNIMPLEMENTED` error and closes. The host accepts application traffic after sending `HelloAck`, and the client accepts it after validating `HelloAck`. Either peer closes on earlier application traffic. The envelope version identifies the framing contract and has no effect on the game's ruleset version.

## Frames and bounds

A stream frame starts with an unsigned four-byte big-endian length, followed by that many bytes of serialized envelope data. A message-based transport carries exactly one such frame per message. The length covers the envelope only. Zero-length frames and frames longer than 64 KiB are invalid. The decoder rejects an invalid length before allocating or reading the body. On malformed framing or an unparseable envelope, close the connection.

A request, response or associated error is one logical message. If it does not fit in one frame, the sender emits consecutive chunks for the same logical message, with the chunk index starting at zero and `final` set on the last chunk. A single-frame message uses index zero and `final = true`. A receiver accepts at most one incomplete logical message per direction, with a 1 MiB reassembled payload limit. Reject nonconsecutive chunks, changed correlation ID or message kind, and declared or accumulated sizes beyond the limit. Discard incomplete messages when the connection closes. Control frames are single-frame messages.

An empty protobuf payload is valid in a single final frame. Each chunk of a multi-frame message carries at least one payload byte. This bounds both the reassembled byte count and the number of chunks the receiver can accept for a message.

## Requests and replies

The client supplies a nonzero unsigned 64-bit correlation ID unique among its outstanding requests on that connection, the service method name, and the serialized request. The host replies with the same correlation ID, either with the method's protobuf response or an error. The envelope correlation ID tracks transport replies. The request ID inside the service payload retains its principal scope, retention, and deduplication semantics.

An error carries the canonical service status code and optional serialized [ErrorInfo](../api/dekki/card/v1/common.proto), with the same meaning as the HTTP mapping. A connection-level error uses correlation ID zero. Neither peer includes credentials or private game data in envelope diagnostics. An unknown method receives `UNIMPLEMENTED`.

Either peer may send a `Ping` with a nonzero nonce. The peer answers with `Pong` carrying the same nonce. Keepalives confirm transport liveness and never change table state. An implementation can close an unresponsive connection and re-establish transport through the normal pairing and authentication path.

## Reconnect

Transport loss does not prove that a command failed. After reconnecting, a client can retry the exact payload with its original service request ID to recover a committed response, using a fresh transport correlation ID. Resume reads after the last applied event cursor, or fetch an authorized snapshot when the cursor is too old. Switching between LAN and Nearby preserves the authenticated table identity, request IDs and event cursors. A reconnect never elects a new local writer.
