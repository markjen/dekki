//
//  Generated code. Do not modify.
//  source: dekki/card/v1/euchre.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// The phase of a Euchre hand.
class EuchrePhase extends $pb.ProtobufEnum {
  static const EuchrePhase EUCHRE_PHASE_UNSPECIFIED =
      EuchrePhase._(0, _omitEnumNames ? '' : 'EUCHRE_PHASE_UNSPECIFIED');
  static const EuchrePhase EUCHRE_PHASE_BID_ROUND_ONE =
      EuchrePhase._(1, _omitEnumNames ? '' : 'EUCHRE_PHASE_BID_ROUND_ONE');
  static const EuchrePhase EUCHRE_PHASE_BID_ROUND_TWO =
      EuchrePhase._(2, _omitEnumNames ? '' : 'EUCHRE_PHASE_BID_ROUND_TWO');
  static const EuchrePhase EUCHRE_PHASE_DEALER_DISCARD =
      EuchrePhase._(3, _omitEnumNames ? '' : 'EUCHRE_PHASE_DEALER_DISCARD');
  static const EuchrePhase EUCHRE_PHASE_DECLARE_ALONE =
      EuchrePhase._(4, _omitEnumNames ? '' : 'EUCHRE_PHASE_DECLARE_ALONE');
  static const EuchrePhase EUCHRE_PHASE_PLAY =
      EuchrePhase._(5, _omitEnumNames ? '' : 'EUCHRE_PHASE_PLAY');
  static const EuchrePhase EUCHRE_PHASE_COMPLETE =
      EuchrePhase._(6, _omitEnumNames ? '' : 'EUCHRE_PHASE_COMPLETE');
  static const EuchrePhase EUCHRE_PHASE_DECLARE_DEFEND_ALONE = EuchrePhase._(
      7, _omitEnumNames ? '' : 'EUCHRE_PHASE_DECLARE_DEFEND_ALONE');

  static const $core.List<EuchrePhase> values = <EuchrePhase>[
    EUCHRE_PHASE_UNSPECIFIED,
    EUCHRE_PHASE_BID_ROUND_ONE,
    EUCHRE_PHASE_BID_ROUND_TWO,
    EUCHRE_PHASE_DEALER_DISCARD,
    EUCHRE_PHASE_DECLARE_ALONE,
    EUCHRE_PHASE_PLAY,
    EUCHRE_PHASE_COMPLETE,
    EUCHRE_PHASE_DECLARE_DEFEND_ALONE,
  ];

  static final $core.Map<$core.int, EuchrePhase> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static EuchrePhase? valueOf($core.int value) => _byValue[value];

  const EuchrePhase._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
