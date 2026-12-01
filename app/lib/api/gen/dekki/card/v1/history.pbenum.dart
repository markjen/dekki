//
//  Generated code. Do not modify.
//  source: dekki/card/v1/history.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// The outcome of a completed hand.
class HandOutcome extends $pb.ProtobufEnum {
  static const HandOutcome HAND_OUTCOME_UNSPECIFIED =
      HandOutcome._(0, _omitEnumNames ? '' : 'HAND_OUTCOME_UNSPECIFIED');
  static const HandOutcome HAND_OUTCOME_PLAYED =
      HandOutcome._(1, _omitEnumNames ? '' : 'HAND_OUTCOME_PLAYED');
  static const HandOutcome HAND_OUTCOME_VOID =
      HandOutcome._(2, _omitEnumNames ? '' : 'HAND_OUTCOME_VOID');

  static const $core.List<HandOutcome> values = <HandOutcome>[
    HAND_OUTCOME_UNSPECIFIED,
    HAND_OUTCOME_PLAYED,
    HAND_OUTCOME_VOID,
  ];

  static final $core.Map<$core.int, HandOutcome> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static HandOutcome? valueOf($core.int value) => _byValue[value];

  const HandOutcome._($core.int v, $core.String n) : super(v, n);
}

/// Why a chip ledger entry was recorded.
class ChipEntryKind extends $pb.ProtobufEnum {
  static const ChipEntryKind CHIP_ENTRY_KIND_UNSPECIFIED =
      ChipEntryKind._(0, _omitEnumNames ? '' : 'CHIP_ENTRY_KIND_UNSPECIFIED');
  static const ChipEntryKind CHIP_ENTRY_KIND_HOST_ADJUSTMENT = ChipEntryKind._(
      1, _omitEnumNames ? '' : 'CHIP_ENTRY_KIND_HOST_ADJUSTMENT');
  static const ChipEntryKind CHIP_ENTRY_KIND_CONTRIBUTION =
      ChipEntryKind._(2, _omitEnumNames ? '' : 'CHIP_ENTRY_KIND_CONTRIBUTION');
  static const ChipEntryKind CHIP_ENTRY_KIND_AWARD =
      ChipEntryKind._(3, _omitEnumNames ? '' : 'CHIP_ENTRY_KIND_AWARD');
  static const ChipEntryKind CHIP_ENTRY_KIND_REFUND =
      ChipEntryKind._(4, _omitEnumNames ? '' : 'CHIP_ENTRY_KIND_REFUND');

  static const $core.List<ChipEntryKind> values = <ChipEntryKind>[
    CHIP_ENTRY_KIND_UNSPECIFIED,
    CHIP_ENTRY_KIND_HOST_ADJUSTMENT,
    CHIP_ENTRY_KIND_CONTRIBUTION,
    CHIP_ENTRY_KIND_AWARD,
    CHIP_ENTRY_KIND_REFUND,
  ];

  static final $core.Map<$core.int, ChipEntryKind> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static ChipEntryKind? valueOf($core.int value) => _byValue[value];

  const ChipEntryKind._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
