//
//  Generated code. Do not modify.
//  source: dekki/nearby/v1/envelope.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use chunkKindDescriptor instead')
const ChunkKind$json = {
  '1': 'ChunkKind',
  '2': [
    {'1': 'CHUNK_KIND_UNSPECIFIED', '2': 0},
    {'1': 'CHUNK_KIND_REQUEST', '2': 1},
    {'1': 'CHUNK_KIND_RESPONSE', '2': 2},
    {'1': 'CHUNK_KIND_ERROR', '2': 3},
  ],
};

/// Descriptor for `ChunkKind`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List chunkKindDescriptor = $convert.base64Decode(
    'CglDaHVua0tpbmQSGgoWQ0hVTktfS0lORF9VTlNQRUNJRklFRBAAEhYKEkNIVU5LX0tJTkRfUk'
    'VRVUVTVBABEhcKE0NIVU5LX0tJTkRfUkVTUE9OU0UQAhIUChBDSFVOS19LSU5EX0VSUk9SEAM=');

@$core.Deprecated('Use envelopeDescriptor instead')
const Envelope$json = {
  '1': 'Envelope',
  '2': [
    {
      '1': 'hello',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.Hello',
      '9': 0,
      '10': 'hello'
    },
    {
      '1': 'hello_ack',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.HelloAck',
      '9': 0,
      '10': 'helloAck'
    },
    {
      '1': 'chunk',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.Chunk',
      '9': 0,
      '10': 'chunk'
    },
    {
      '1': 'ping',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.Ping',
      '9': 0,
      '10': 'ping'
    },
    {
      '1': 'pong',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.Pong',
      '9': 0,
      '10': 'pong'
    },
    {
      '1': 'connection_error',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.nearby.v1.RpcError',
      '9': 0,
      '10': 'connectionError'
    },
  ],
  '8': [
    {'1': 'body'},
  ],
};

/// Descriptor for `Envelope`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List envelopeDescriptor = $convert.base64Decode(
    'CghFbnZlbG9wZRIuCgVoZWxsbxgBIAEoCzIWLmRla2tpLm5lYXJieS52MS5IZWxsb0gAUgVoZW'
    'xsbxI4CgloZWxsb19hY2sYAiABKAsyGS5kZWtraS5uZWFyYnkudjEuSGVsbG9BY2tIAFIIaGVs'
    'bG9BY2sSLgoFY2h1bmsYAyABKAsyFi5kZWtraS5uZWFyYnkudjEuQ2h1bmtIAFIFY2h1bmsSKw'
    'oEcGluZxgEIAEoCzIVLmRla2tpLm5lYXJieS52MS5QaW5nSABSBHBpbmcSKwoEcG9uZxgFIAEo'
    'CzIVLmRla2tpLm5lYXJieS52MS5Qb25nSABSBHBvbmcSRgoQY29ubmVjdGlvbl9lcnJvchgGIA'
    'EoCzIZLmRla2tpLm5lYXJieS52MS5ScGNFcnJvckgAUg9jb25uZWN0aW9uRXJyb3JCBgoEYm9k'
    'eQ==');

@$core.Deprecated('Use helloDescriptor instead')
const Hello$json = {
  '1': 'Hello',
  '2': [
    {'1': 'versions', '3': 1, '4': 3, '5': 13, '10': 'versions'},
  ],
};

/// Descriptor for `Hello`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List helloDescriptor =
    $convert.base64Decode('CgVIZWxsbxIaCgh2ZXJzaW9ucxgBIAMoDVIIdmVyc2lvbnM=');

@$core.Deprecated('Use helloAckDescriptor instead')
const HelloAck$json = {
  '1': 'HelloAck',
  '2': [
    {'1': 'version', '3': 1, '4': 1, '5': 13, '10': 'version'},
  ],
};

/// Descriptor for `HelloAck`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List helloAckDescriptor =
    $convert.base64Decode('CghIZWxsb0FjaxIYCgd2ZXJzaW9uGAEgASgNUgd2ZXJzaW9u');

@$core.Deprecated('Use chunkDescriptor instead')
const Chunk$json = {
  '1': 'Chunk',
  '2': [
    {'1': 'correlation_id', '3': 1, '4': 1, '5': 4, '10': 'correlationId'},
    {
      '1': 'kind',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.nearby.v1.ChunkKind',
      '10': 'kind'
    },
    {'1': 'index', '3': 3, '4': 1, '5': 13, '10': 'index'},
    {'1': 'final_chunk', '3': 4, '4': 1, '5': 8, '10': 'finalChunk'},
    {'1': 'method', '3': 5, '4': 1, '5': 9, '10': 'method'},
    {'1': 'payload', '3': 6, '4': 1, '5': 12, '10': 'payload'},
  ],
};

/// Descriptor for `Chunk`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List chunkDescriptor = $convert.base64Decode(
    'CgVDaHVuaxIlCg5jb3JyZWxhdGlvbl9pZBgBIAEoBFINY29ycmVsYXRpb25JZBIuCgRraW5kGA'
    'IgASgOMhouZGVra2kubmVhcmJ5LnYxLkNodW5rS2luZFIEa2luZBIUCgVpbmRleBgDIAEoDVIF'
    'aW5kZXgSHwoLZmluYWxfY2h1bmsYBCABKAhSCmZpbmFsQ2h1bmsSFgoGbWV0aG9kGAUgASgJUg'
    'ZtZXRob2QSGAoHcGF5bG9hZBgGIAEoDFIHcGF5bG9hZA==');

@$core.Deprecated('Use rpcErrorDescriptor instead')
const RpcError$json = {
  '1': 'RpcError',
  '2': [
    {'1': 'code', '3': 1, '4': 1, '5': 13, '10': 'code'},
    {'1': 'error_info', '3': 2, '4': 1, '5': 12, '10': 'errorInfo'},
  ],
};

/// Descriptor for `RpcError`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List rpcErrorDescriptor = $convert.base64Decode(
    'CghScGNFcnJvchISCgRjb2RlGAEgASgNUgRjb2RlEh0KCmVycm9yX2luZm8YAiABKAxSCWVycm'
    '9ySW5mbw==');

@$core.Deprecated('Use pingDescriptor instead')
const Ping$json = {
  '1': 'Ping',
  '2': [
    {'1': 'nonce', '3': 1, '4': 1, '5': 4, '10': 'nonce'},
  ],
};

/// Descriptor for `Ping`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List pingDescriptor =
    $convert.base64Decode('CgRQaW5nEhQKBW5vbmNlGAEgASgEUgVub25jZQ==');

@$core.Deprecated('Use pongDescriptor instead')
const Pong$json = {
  '1': 'Pong',
  '2': [
    {'1': 'nonce', '3': 1, '4': 1, '5': 4, '10': 'nonce'},
  ],
};

/// Descriptor for `Pong`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List pongDescriptor =
    $convert.base64Decode('CgRQb25nEhQKBW5vbmNlGAEgASgEUgVub25jZQ==');
