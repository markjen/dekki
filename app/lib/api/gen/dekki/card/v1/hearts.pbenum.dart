//
//  Generated code. Do not modify.
//  source: dekki/card/v1/hearts.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// The pass direction for a hand.
class HeartsPassDirection extends $pb.ProtobufEnum {
  static const HeartsPassDirection HEARTS_PASS_DIRECTION_UNSPECIFIED =
      HeartsPassDirection._(
          0, _omitEnumNames ? '' : 'HEARTS_PASS_DIRECTION_UNSPECIFIED');
  static const HeartsPassDirection HEARTS_PASS_DIRECTION_LEFT =
      HeartsPassDirection._(
          1, _omitEnumNames ? '' : 'HEARTS_PASS_DIRECTION_LEFT');
  static const HeartsPassDirection HEARTS_PASS_DIRECTION_RIGHT =
      HeartsPassDirection._(
          2, _omitEnumNames ? '' : 'HEARTS_PASS_DIRECTION_RIGHT');
  static const HeartsPassDirection HEARTS_PASS_DIRECTION_ACROSS =
      HeartsPassDirection._(
          3, _omitEnumNames ? '' : 'HEARTS_PASS_DIRECTION_ACROSS');
  static const HeartsPassDirection HEARTS_PASS_DIRECTION_HOLD =
      HeartsPassDirection._(
          4, _omitEnumNames ? '' : 'HEARTS_PASS_DIRECTION_HOLD');

  static const $core.List<HeartsPassDirection> values = <HeartsPassDirection>[
    HEARTS_PASS_DIRECTION_UNSPECIFIED,
    HEARTS_PASS_DIRECTION_LEFT,
    HEARTS_PASS_DIRECTION_RIGHT,
    HEARTS_PASS_DIRECTION_ACROSS,
    HEARTS_PASS_DIRECTION_HOLD,
  ];

  static final $core.Map<$core.int, HeartsPassDirection> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static HeartsPassDirection? valueOf($core.int value) => _byValue[value];

  const HeartsPassDirection._($core.int v, $core.String n) : super(v, n);
}

/// The hand phase.
class HeartsPhase extends $pb.ProtobufEnum {
  static const HeartsPhase HEARTS_PHASE_UNSPECIFIED =
      HeartsPhase._(0, _omitEnumNames ? '' : 'HEARTS_PHASE_UNSPECIFIED');
  static const HeartsPhase HEARTS_PHASE_PASSING =
      HeartsPhase._(1, _omitEnumNames ? '' : 'HEARTS_PHASE_PASSING');
  static const HeartsPhase HEARTS_PHASE_PLAYING =
      HeartsPhase._(2, _omitEnumNames ? '' : 'HEARTS_PHASE_PLAYING');
  static const HeartsPhase HEARTS_PHASE_COMPLETE =
      HeartsPhase._(3, _omitEnumNames ? '' : 'HEARTS_PHASE_COMPLETE');

  static const $core.List<HeartsPhase> values = <HeartsPhase>[
    HEARTS_PHASE_UNSPECIFIED,
    HEARTS_PHASE_PASSING,
    HEARTS_PHASE_PLAYING,
    HEARTS_PHASE_COMPLETE,
  ];

  static final $core.Map<$core.int, HeartsPhase> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static HeartsPhase? valueOf($core.int value) => _byValue[value];

  const HeartsPhase._($core.int v, $core.String n) : super(v, n);
}

/// Why a card may not be played (or a pass may not be submitted).
/// Machine-readable; clients render the human-readable explanation from
/// HeartsCardLegality.explanation, which the engine fills in.
class HeartsIllegalReason extends $pb.ProtobufEnum {
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_UNSPECIFIED =
      HeartsIllegalReason._(
          0, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_UNSPECIFIED');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_NOT_YOUR_TURN =
      HeartsIllegalReason._(
          1, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_NOT_YOUR_TURN');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_NOT_IN_HAND =
      HeartsIllegalReason._(
          2, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_NOT_IN_HAND');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT =
      HeartsIllegalReason._(
          3, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT');
  static const HeartsIllegalReason
      HEARTS_ILLEGAL_REASON_MUST_LEAD_TWO_OF_CLUBS = HeartsIllegalReason._(4,
          _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_MUST_LEAD_TWO_OF_CLUBS');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_HEARTS_NOT_BROKEN =
      HeartsIllegalReason._(
          5, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_HEARTS_NOT_BROKEN');
  static const HeartsIllegalReason
      HEARTS_ILLEGAL_REASON_NO_POINTS_ON_FIRST_TRICK = HeartsIllegalReason._(
          6,
          _omitEnumNames
              ? ''
              : 'HEARTS_ILLEGAL_REASON_NO_POINTS_ON_FIRST_TRICK');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_WRONG_PHASE =
      HeartsIllegalReason._(
          7, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_WRONG_PHASE');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_ALREADY_PASSED =
      HeartsIllegalReason._(
          8, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_ALREADY_PASSED');
  static const HeartsIllegalReason HEARTS_ILLEGAL_REASON_DUPLICATE_PASS_CARD =
      HeartsIllegalReason._(
          9, _omitEnumNames ? '' : 'HEARTS_ILLEGAL_REASON_DUPLICATE_PASS_CARD');

  static const $core.List<HeartsIllegalReason> values = <HeartsIllegalReason>[
    HEARTS_ILLEGAL_REASON_UNSPECIFIED,
    HEARTS_ILLEGAL_REASON_NOT_YOUR_TURN,
    HEARTS_ILLEGAL_REASON_NOT_IN_HAND,
    HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT,
    HEARTS_ILLEGAL_REASON_MUST_LEAD_TWO_OF_CLUBS,
    HEARTS_ILLEGAL_REASON_HEARTS_NOT_BROKEN,
    HEARTS_ILLEGAL_REASON_NO_POINTS_ON_FIRST_TRICK,
    HEARTS_ILLEGAL_REASON_WRONG_PHASE,
    HEARTS_ILLEGAL_REASON_ALREADY_PASSED,
    HEARTS_ILLEGAL_REASON_DUPLICATE_PASS_CARD,
  ];

  static final $core.Map<$core.int, HeartsIllegalReason> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static HeartsIllegalReason? valueOf($core.int value) => _byValue[value];

  const HeartsIllegalReason._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
