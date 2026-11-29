//
//  Generated code. Do not modify.
//  source: dekki/nearby/v1/envelope.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// Which unary application message the chunk belongs to.
class ChunkKind extends $pb.ProtobufEnum {
  static const ChunkKind CHUNK_KIND_UNSPECIFIED =
      ChunkKind._(0, _omitEnumNames ? '' : 'CHUNK_KIND_UNSPECIFIED');
  static const ChunkKind CHUNK_KIND_REQUEST =
      ChunkKind._(1, _omitEnumNames ? '' : 'CHUNK_KIND_REQUEST');
  static const ChunkKind CHUNK_KIND_RESPONSE =
      ChunkKind._(2, _omitEnumNames ? '' : 'CHUNK_KIND_RESPONSE');
  static const ChunkKind CHUNK_KIND_ERROR =
      ChunkKind._(3, _omitEnumNames ? '' : 'CHUNK_KIND_ERROR');

  static const $core.List<ChunkKind> values = <ChunkKind>[
    CHUNK_KIND_UNSPECIFIED,
    CHUNK_KIND_REQUEST,
    CHUNK_KIND_RESPONSE,
    CHUNK_KIND_ERROR,
  ];

  static final $core.Map<$core.int, ChunkKind> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static ChunkKind? valueOf($core.int value) => _byValue[value];

  const ChunkKind._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
