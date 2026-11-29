//
//  Generated code. Do not modify.
//  source: dekki/card/v1/holdem.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

class BetKind extends $pb.ProtobufEnum {
  static const BetKind BET_KIND_UNSPECIFIED =
      BetKind._(0, _omitEnumNames ? '' : 'BET_KIND_UNSPECIFIED');
  static const BetKind BET_KIND_BLIND =
      BetKind._(1, _omitEnumNames ? '' : 'BET_KIND_BLIND');
  static const BetKind BET_KIND_CHECK =
      BetKind._(2, _omitEnumNames ? '' : 'BET_KIND_CHECK');
  static const BetKind BET_KIND_CALL =
      BetKind._(3, _omitEnumNames ? '' : 'BET_KIND_CALL');
  static const BetKind BET_KIND_BET =
      BetKind._(4, _omitEnumNames ? '' : 'BET_KIND_BET');
  static const BetKind BET_KIND_RAISE =
      BetKind._(5, _omitEnumNames ? '' : 'BET_KIND_RAISE');
  static const BetKind BET_KIND_FOLD =
      BetKind._(6, _omitEnumNames ? '' : 'BET_KIND_FOLD');
  static const BetKind BET_KIND_ALL_IN =
      BetKind._(7, _omitEnumNames ? '' : 'BET_KIND_ALL_IN');

  static const $core.List<BetKind> values = <BetKind>[
    BET_KIND_UNSPECIFIED,
    BET_KIND_BLIND,
    BET_KIND_CHECK,
    BET_KIND_CALL,
    BET_KIND_BET,
    BET_KIND_RAISE,
    BET_KIND_FOLD,
    BET_KIND_ALL_IN,
  ];

  static final $core.Map<$core.int, BetKind> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static BetKind? valueOf($core.int value) => _byValue[value];

  const BetKind._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
