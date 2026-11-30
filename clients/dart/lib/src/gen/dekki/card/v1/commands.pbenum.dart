//
//  Generated code. Do not modify.
//  source: dekki/card/v1/commands.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// The kind of a host stack adjustment (#63). Grant adds chips, correction
/// fixes a mistake up or down, removal takes chips away.
class AdjustKind extends $pb.ProtobufEnum {
  static const AdjustKind ADJUST_KIND_UNSPECIFIED =
      AdjustKind._(0, _omitEnumNames ? '' : 'ADJUST_KIND_UNSPECIFIED');
  static const AdjustKind ADJUST_KIND_GRANT =
      AdjustKind._(1, _omitEnumNames ? '' : 'ADJUST_KIND_GRANT');
  static const AdjustKind ADJUST_KIND_CORRECTION =
      AdjustKind._(2, _omitEnumNames ? '' : 'ADJUST_KIND_CORRECTION');
  static const AdjustKind ADJUST_KIND_REMOVAL =
      AdjustKind._(3, _omitEnumNames ? '' : 'ADJUST_KIND_REMOVAL');

  static const $core.List<AdjustKind> values = <AdjustKind>[
    ADJUST_KIND_UNSPECIFIED,
    ADJUST_KIND_GRANT,
    ADJUST_KIND_CORRECTION,
    ADJUST_KIND_REMOVAL,
  ];

  static final $core.Map<$core.int, AdjustKind> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static AdjustKind? valueOf($core.int value) => _byValue[value];

  const AdjustKind._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
