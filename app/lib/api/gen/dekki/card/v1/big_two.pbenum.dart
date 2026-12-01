//
//  Generated code. Do not modify.
//  source: dekki/card/v1/big_two.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

/// The kind of a Big Two combination (docs/rules/big-two.md).
/// Combinations are listed in ascending strength: a higher category beats
/// any combination in a lower category.
class BigTwoCombination extends $pb.ProtobufEnum {
  static const BigTwoCombination BIG_TWO_COMBINATION_UNSPECIFIED =
      BigTwoCombination._(
          0, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_UNSPECIFIED');
  static const BigTwoCombination BIG_TWO_COMBINATION_SINGLE =
      BigTwoCombination._(
          1, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_SINGLE');
  static const BigTwoCombination BIG_TWO_COMBINATION_PAIR =
      BigTwoCombination._(2, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_PAIR');
  static const BigTwoCombination BIG_TWO_COMBINATION_TRIPLE =
      BigTwoCombination._(
          3, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_TRIPLE');
  static const BigTwoCombination BIG_TWO_COMBINATION_STRAIGHT =
      BigTwoCombination._(
          4, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_STRAIGHT');
  static const BigTwoCombination BIG_TWO_COMBINATION_FLUSH =
      BigTwoCombination._(5, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_FLUSH');
  static const BigTwoCombination BIG_TWO_COMBINATION_FULL_HOUSE =
      BigTwoCombination._(
          6, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_FULL_HOUSE');
  static const BigTwoCombination BIG_TWO_COMBINATION_FOUR_OF_A_KIND =
      BigTwoCombination._(
          7, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_FOUR_OF_A_KIND');
  static const BigTwoCombination BIG_TWO_COMBINATION_STRAIGHT_FLUSH =
      BigTwoCombination._(
          8, _omitEnumNames ? '' : 'BIG_TWO_COMBINATION_STRAIGHT_FLUSH');

  static const $core.List<BigTwoCombination> values = <BigTwoCombination>[
    BIG_TWO_COMBINATION_UNSPECIFIED,
    BIG_TWO_COMBINATION_SINGLE,
    BIG_TWO_COMBINATION_PAIR,
    BIG_TWO_COMBINATION_TRIPLE,
    BIG_TWO_COMBINATION_STRAIGHT,
    BIG_TWO_COMBINATION_FLUSH,
    BIG_TWO_COMBINATION_FULL_HOUSE,
    BIG_TWO_COMBINATION_FOUR_OF_A_KIND,
    BIG_TWO_COMBINATION_STRAIGHT_FLUSH,
  ];

  static final $core.Map<$core.int, BigTwoCombination> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static BigTwoCombination? valueOf($core.int value) => _byValue[value];

  const BigTwoCombination._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
