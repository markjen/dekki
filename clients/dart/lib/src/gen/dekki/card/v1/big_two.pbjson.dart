//
//  Generated code. Do not modify.
//  source: dekki/card/v1/big_two.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use bigTwoCombinationDescriptor instead')
const BigTwoCombination$json = {
  '1': 'BigTwoCombination',
  '2': [
    {'1': 'BIG_TWO_COMBINATION_UNSPECIFIED', '2': 0},
    {'1': 'BIG_TWO_COMBINATION_SINGLE', '2': 1},
    {'1': 'BIG_TWO_COMBINATION_PAIR', '2': 2},
    {'1': 'BIG_TWO_COMBINATION_TRIPLE', '2': 3},
    {'1': 'BIG_TWO_COMBINATION_STRAIGHT', '2': 4},
    {'1': 'BIG_TWO_COMBINATION_FLUSH', '2': 5},
    {'1': 'BIG_TWO_COMBINATION_FULL_HOUSE', '2': 6},
    {'1': 'BIG_TWO_COMBINATION_FOUR_OF_A_KIND', '2': 7},
    {'1': 'BIG_TWO_COMBINATION_STRAIGHT_FLUSH', '2': 8},
  ],
};

/// Descriptor for `BigTwoCombination`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List bigTwoCombinationDescriptor = $convert.base64Decode(
    'ChFCaWdUd29Db21iaW5hdGlvbhIjCh9CSUdfVFdPX0NPTUJJTkFUSU9OX1VOU1BFQ0lGSUVEEA'
    'ASHgoaQklHX1RXT19DT01CSU5BVElPTl9TSU5HTEUQARIcChhCSUdfVFdPX0NPTUJJTkFUSU9O'
    'X1BBSVIQAhIeChpCSUdfVFdPX0NPTUJJTkFUSU9OX1RSSVBMRRADEiAKHEJJR19UV09fQ09NQk'
    'lOQVRJT05fU1RSQUlHSFQQBBIdChlCSUdfVFdPX0NPTUJJTkFUSU9OX0ZMVVNIEAUSIgoeQklH'
    'X1RXT19DT01CSU5BVElPTl9GVUxMX0hPVVNFEAYSJgoiQklHX1RXT19DT01CSU5BVElPTl9GT1'
    'VSX09GX0FfS0lORBAHEiYKIkJJR19UV09fQ09NQklOQVRJT05fU1RSQUlHSFRfRkxVU0gQCA==');

@$core.Deprecated('Use bigTwoRulesDescriptor instead')
const BigTwoRules$json = {
  '1': 'BigTwoRules',
  '2': [
    {
      '1': 'three_diamonds_every_hand',
      '3': 1,
      '4': 1,
      '5': 8,
      '10': 'threeDiamondsEveryHand'
    },
    {'1': 'stop_on_first_out', '3': 2, '4': 1, '5': 8, '10': 'stopOnFirstOut'},
  ],
};

/// Descriptor for `BigTwoRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bigTwoRulesDescriptor = $convert.base64Decode(
    'CgtCaWdUd29SdWxlcxI5Chl0aHJlZV9kaWFtb25kc19ldmVyeV9oYW5kGAEgASgIUhZ0aHJlZU'
    'RpYW1vbmRzRXZlcnlIYW5kEikKEXN0b3Bfb25fZmlyc3Rfb3V0GAIgASgIUg5zdG9wT25GaXJz'
    'dE91dA==');

@$core.Deprecated('Use bigTwoCommandDescriptor instead')
const BigTwoCommand$json = {
  '1': 'BigTwoCommand',
  '2': [
    {
      '1': 'play_cards',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '9': 0,
      '10': 'playCards'
    },
    {
      '1': 'pass_turn',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'passTurn'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `BigTwoCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bigTwoCommandDescriptor = $convert.base64Decode(
    'Cg1CaWdUd29Db21tYW5kEjgKCnBsYXlfY2FyZHMYASABKAsyFy5kZWtraS5jYXJkLnYxLkNhcm'
    'RMaXN0SABSCXBsYXlDYXJkcxIzCglwYXNzX3R1cm4YAiABKAsyFC5kZWtraS5jYXJkLnYxLkVt'
    'cHR5SABSCHBhc3NUdXJuQggKBmFjdGlvbg==');

@$core.Deprecated('Use bigTwoPatternGroupDescriptor instead')
const BigTwoPatternGroup$json = {
  '1': 'BigTwoPatternGroup',
  '2': [
    {
      '1': 'kind',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.BigTwoCombination',
      '10': 'kind'
    },
    {
      '1': 'options',
      '3': 2,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '10': 'options'
    },
  ],
};

/// Descriptor for `BigTwoPatternGroup`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bigTwoPatternGroupDescriptor = $convert.base64Decode(
    'ChJCaWdUd29QYXR0ZXJuR3JvdXASNAoEa2luZBgBIAEoDjIgLmRla2tpLmNhcmQudjEuQmlnVH'
    'dvQ29tYmluYXRpb25SBGtpbmQSMQoHb3B0aW9ucxgCIAMoCzIXLmRla2tpLmNhcmQudjEuQ2Fy'
    'ZExpc3RSB29wdGlvbnM=');

@$core.Deprecated('Use bigTwoViewDescriptor instead')
const BigTwoView$json = {
  '1': 'BigTwoView',
  '2': [
    {
      '1': 'current_play',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '10': 'currentPlay'
    },
    {
      '1': 'current_owner_seat',
      '3': 2,
      '4': 1,
      '5': 13,
      '9': 0,
      '10': 'currentOwnerSeat',
      '17': true
    },
    {'1': 'passed_seats', '3': 3, '4': 3, '5': 13, '10': 'passedSeats'},
    {'1': 'turn_seat', '3': 4, '4': 1, '5': 13, '10': 'turnSeat'},
    {'1': 'finish_order', '3': 5, '4': 3, '5': 13, '10': 'finishOrder'},
    {'1': 'cards_left', '3': 6, '4': 3, '5': 13, '10': 'cardsLeft'},
    {'1': 'hand_complete', '3': 7, '4': 1, '5': 8, '10': 'handComplete'},
    {
      '1': 'pattern_groups',
      '3': 8,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.BigTwoPatternGroup',
      '10': 'patternGroups'
    },
    {
      '1': 'opening_card_required',
      '3': 9,
      '4': 1,
      '5': 8,
      '10': 'openingCardRequired'
    },
  ],
  '8': [
    {'1': '_current_owner_seat'},
  ],
};

/// Descriptor for `BigTwoView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bigTwoViewDescriptor = $convert.base64Decode(
    'CgpCaWdUd29WaWV3EjoKDGN1cnJlbnRfcGxheRgBIAEoCzIXLmRla2tpLmNhcmQudjEuQ2FyZE'
    'xpc3RSC2N1cnJlbnRQbGF5EjEKEmN1cnJlbnRfb3duZXJfc2VhdBgCIAEoDUgAUhBjdXJyZW50'
    'T3duZXJTZWF0iAEBEiEKDHBhc3NlZF9zZWF0cxgDIAMoDVILcGFzc2VkU2VhdHMSGwoJdHVybl'
    '9zZWF0GAQgASgNUgh0dXJuU2VhdBIhCgxmaW5pc2hfb3JkZXIYBSADKA1SC2ZpbmlzaE9yZGVy'
    'Eh0KCmNhcmRzX2xlZnQYBiADKA1SCWNhcmRzTGVmdBIjCg1oYW5kX2NvbXBsZXRlGAcgASgIUg'
    'xoYW5kQ29tcGxldGUSSAoOcGF0dGVybl9ncm91cHMYCCADKAsyIS5kZWtraS5jYXJkLnYxLkJp'
    'Z1R3b1BhdHRlcm5Hcm91cFINcGF0dGVybkdyb3VwcxIyChVvcGVuaW5nX2NhcmRfcmVxdWlyZW'
    'QYCSABKAhSE29wZW5pbmdDYXJkUmVxdWlyZWRCFQoTX2N1cnJlbnRfb3duZXJfc2VhdA==');
