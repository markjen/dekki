//
//  Generated code. Do not modify.
//  source: dekki/card/v1/hearts.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use heartsPassDirectionDescriptor instead')
const HeartsPassDirection$json = {
  '1': 'HeartsPassDirection',
  '2': [
    {'1': 'HEARTS_PASS_DIRECTION_UNSPECIFIED', '2': 0},
    {'1': 'HEARTS_PASS_DIRECTION_LEFT', '2': 1},
    {'1': 'HEARTS_PASS_DIRECTION_RIGHT', '2': 2},
    {'1': 'HEARTS_PASS_DIRECTION_ACROSS', '2': 3},
    {'1': 'HEARTS_PASS_DIRECTION_HOLD', '2': 4},
  ],
};

/// Descriptor for `HeartsPassDirection`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List heartsPassDirectionDescriptor = $convert.base64Decode(
    'ChNIZWFydHNQYXNzRGlyZWN0aW9uEiUKIUhFQVJUU19QQVNTX0RJUkVDVElPTl9VTlNQRUNJRk'
    'lFRBAAEh4KGkhFQVJUU19QQVNTX0RJUkVDVElPTl9MRUZUEAESHwobSEVBUlRTX1BBU1NfRElS'
    'RUNUSU9OX1JJR0hUEAISIAocSEVBUlRTX1BBU1NfRElSRUNUSU9OX0FDUk9TUxADEh4KGkhFQV'
    'JUU19QQVNTX0RJUkVDVElPTl9IT0xEEAQ=');

@$core.Deprecated('Use heartsPhaseDescriptor instead')
const HeartsPhase$json = {
  '1': 'HeartsPhase',
  '2': [
    {'1': 'HEARTS_PHASE_UNSPECIFIED', '2': 0},
    {'1': 'HEARTS_PHASE_PASSING', '2': 1},
    {'1': 'HEARTS_PHASE_PLAYING', '2': 2},
    {'1': 'HEARTS_PHASE_COMPLETE', '2': 3},
  ],
};

/// Descriptor for `HeartsPhase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List heartsPhaseDescriptor = $convert.base64Decode(
    'CgtIZWFydHNQaGFzZRIcChhIRUFSVFNfUEhBU0VfVU5TUEVDSUZJRUQQABIYChRIRUFSVFNfUE'
    'hBU0VfUEFTU0lORxABEhgKFEhFQVJUU19QSEFTRV9QTEFZSU5HEAISGQoVSEVBUlRTX1BIQVNF'
    'X0NPTVBMRVRFEAM=');

@$core.Deprecated('Use heartsIllegalReasonDescriptor instead')
const HeartsIllegalReason$json = {
  '1': 'HeartsIllegalReason',
  '2': [
    {'1': 'HEARTS_ILLEGAL_REASON_UNSPECIFIED', '2': 0},
    {'1': 'HEARTS_ILLEGAL_REASON_NOT_YOUR_TURN', '2': 1},
    {'1': 'HEARTS_ILLEGAL_REASON_NOT_IN_HAND', '2': 2},
    {'1': 'HEARTS_ILLEGAL_REASON_MUST_FOLLOW_SUIT', '2': 3},
    {'1': 'HEARTS_ILLEGAL_REASON_MUST_LEAD_TWO_OF_CLUBS', '2': 4},
    {'1': 'HEARTS_ILLEGAL_REASON_HEARTS_NOT_BROKEN', '2': 5},
    {'1': 'HEARTS_ILLEGAL_REASON_NO_POINTS_ON_FIRST_TRICK', '2': 6},
    {'1': 'HEARTS_ILLEGAL_REASON_WRONG_PHASE', '2': 7},
    {'1': 'HEARTS_ILLEGAL_REASON_ALREADY_PASSED', '2': 8},
    {'1': 'HEARTS_ILLEGAL_REASON_DUPLICATE_PASS_CARD', '2': 9},
  ],
};

/// Descriptor for `HeartsIllegalReason`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List heartsIllegalReasonDescriptor = $convert.base64Decode(
    'ChNIZWFydHNJbGxlZ2FsUmVhc29uEiUKIUhFQVJUU19JTExFR0FMX1JFQVNPTl9VTlNQRUNJRk'
    'lFRBAAEicKI0hFQVJUU19JTExFR0FMX1JFQVNPTl9OT1RfWU9VUl9UVVJOEAESJQohSEVBUlRT'
    'X0lMTEVHQUxfUkVBU09OX05PVF9JTl9IQU5EEAISKgomSEVBUlRTX0lMTEVHQUxfUkVBU09OX0'
    '1VU1RfRk9MTE9XX1NVSVQQAxIwCixIRUFSVFNfSUxMRUdBTF9SRUFTT05fTVVTVF9MRUFEX1RX'
    'T19PRl9DTFVCUxAEEisKJ0hFQVJUU19JTExFR0FMX1JFQVNPTl9IRUFSVFNfTk9UX0JST0tFTh'
    'AFEjIKLkhFQVJUU19JTExFR0FMX1JFQVNPTl9OT19QT0lOVFNfT05fRklSU1RfVFJJQ0sQBhIl'
    'CiFIRUFSVFNfSUxMRUdBTF9SRUFTT05fV1JPTkdfUEhBU0UQBxIoCiRIRUFSVFNfSUxMRUdBTF'
    '9SRUFTT05fQUxSRUFEWV9QQVNTRUQQCBItCilIRUFSVFNfSUxMRUdBTF9SRUFTT05fRFVQTElD'
    'QVRFX1BBU1NfQ0FSRBAJ');

@$core.Deprecated('Use heartsRulesDescriptor instead')
const HeartsRules$json = {
  '1': 'HeartsRules',
  '2': [
    {'1': 'target_score', '3': 1, '4': 1, '5': 13, '10': 'targetScore'},
  ],
};

/// Descriptor for `HeartsRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List heartsRulesDescriptor = $convert.base64Decode(
    'CgtIZWFydHNSdWxlcxIhCgx0YXJnZXRfc2NvcmUYASABKA1SC3RhcmdldFNjb3Jl');

@$core.Deprecated('Use heartsCommandDescriptor instead')
const HeartsCommand$json = {
  '1': 'HeartsCommand',
  '2': [
    {
      '1': 'pass_cards',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '9': 0,
      '10': 'passCards'
    },
    {
      '1': 'play_card',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '9': 0,
      '10': 'playCard'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `HeartsCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List heartsCommandDescriptor = $convert.base64Decode(
    'Cg1IZWFydHNDb21tYW5kEjgKCnBhc3NfY2FyZHMYASABKAsyFy5kZWtraS5jYXJkLnYxLkNhcm'
    'RMaXN0SABSCXBhc3NDYXJkcxIyCglwbGF5X2NhcmQYAiABKAsyEy5kZWtraS5jYXJkLnYxLkNh'
    'cmRIAFIIcGxheUNhcmRCCAoGYWN0aW9u');

@$core.Deprecated('Use heartsCardLegalityDescriptor instead')
const HeartsCardLegality$json = {
  '1': 'HeartsCardLegality',
  '2': [
    {
      '1': 'card',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'card'
    },
    {'1': 'legal', '3': 2, '4': 1, '5': 8, '10': 'legal'},
    {
      '1': 'illegal_reason',
      '3': 3,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.HeartsIllegalReason',
      '10': 'illegalReason'
    },
    {
      '1': 'led_suit',
      '3': 4,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '10': 'ledSuit'
    },
    {'1': 'explanation', '3': 5, '4': 1, '5': 9, '10': 'explanation'},
  ],
};

/// Descriptor for `HeartsCardLegality`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List heartsCardLegalityDescriptor = $convert.base64Decode(
    'ChJIZWFydHNDYXJkTGVnYWxpdHkSJwoEY2FyZBgBIAEoCzITLmRla2tpLmNhcmQudjEuQ2FyZF'
    'IEY2FyZBIUCgVsZWdhbBgCIAEoCFIFbGVnYWwSSQoOaWxsZWdhbF9yZWFzb24YAyABKA4yIi5k'
    'ZWtraS5jYXJkLnYxLkhlYXJ0c0lsbGVnYWxSZWFzb25SDWlsbGVnYWxSZWFzb24SLgoIbGVkX3'
    'N1aXQYBCABKA4yEy5kZWtraS5jYXJkLnYxLlN1aXRSB2xlZFN1aXQSIAoLZXhwbGFuYXRpb24Y'
    'BSABKAlSC2V4cGxhbmF0aW9u');

@$core.Deprecated('Use heartsTrickCardDescriptor instead')
const HeartsTrickCard$json = {
  '1': 'HeartsTrickCard',
  '2': [
    {'1': 'seat', '3': 1, '4': 1, '5': 13, '10': 'seat'},
    {
      '1': 'card',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'card'
    },
  ],
};

/// Descriptor for `HeartsTrickCard`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List heartsTrickCardDescriptor = $convert.base64Decode(
    'Cg9IZWFydHNUcmlja0NhcmQSEgoEc2VhdBgBIAEoDVIEc2VhdBInCgRjYXJkGAIgASgLMhMuZG'
    'Vra2kuY2FyZC52MS5DYXJkUgRjYXJk');

@$core.Deprecated('Use heartsViewDescriptor instead')
const HeartsView$json = {
  '1': 'HeartsView',
  '2': [
    {
      '1': 'phase',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.HeartsPhase',
      '10': 'phase'
    },
    {
      '1': 'pass_direction',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.HeartsPassDirection',
      '10': 'passDirection'
    },
    {'1': 'hand_number', '3': 3, '4': 1, '5': 13, '10': 'handNumber'},
    {'1': 'match_scores', '3': 4, '4': 3, '5': 17, '10': 'matchScores'},
    {'1': 'target_score', '3': 5, '4': 1, '5': 13, '10': 'targetScore'},
    {'1': 'leader_seat', '3': 6, '4': 1, '5': 13, '10': 'leaderSeat'},
    {'1': 'turn_seat', '3': 7, '4': 1, '5': 13, '10': 'turnSeat'},
    {
      '1': 'trick',
      '3': 8,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HeartsTrickCard',
      '10': 'trick'
    },
    {'1': 'trick_number', '3': 9, '4': 1, '5': 13, '10': 'trickNumber'},
    {'1': 'hearts_broken', '3': 10, '4': 1, '5': 8, '10': 'heartsBroken'},
    {
      '1': 'hand',
      '3': 11,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'hand'
    },
    {
      '1': 'card_legality',
      '3': 12,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HeartsCardLegality',
      '10': 'cardLegality'
    },
    {'1': 'hand_sizes', '3': 13, '4': 3, '5': 13, '10': 'handSizes'},
    {'1': 'taken_points', '3': 14, '4': 3, '5': 17, '10': 'takenPoints'},
    {'1': 'taken_counts', '3': 15, '4': 3, '5': 13, '10': 'takenCounts'},
    {'1': 'passed', '3': 16, '4': 3, '5': 8, '10': 'passed'},
    {'1': 'hand_scores', '3': 17, '4': 3, '5': 17, '10': 'handScores'},
    {'1': 'match_over', '3': 18, '4': 1, '5': 8, '10': 'matchOver'},
    {'1': 'winners', '3': 19, '4': 3, '5': 13, '10': 'winners'},
    {
      '1': 'moon_shooter_seat',
      '3': 20,
      '4': 1,
      '5': 13,
      '10': 'moonShooterSeat'
    },
  ],
};

/// Descriptor for `HeartsView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List heartsViewDescriptor = $convert.base64Decode(
    'CgpIZWFydHNWaWV3EjAKBXBoYXNlGAEgASgOMhouZGVra2kuY2FyZC52MS5IZWFydHNQaGFzZV'
    'IFcGhhc2USSQoOcGFzc19kaXJlY3Rpb24YAiABKA4yIi5kZWtraS5jYXJkLnYxLkhlYXJ0c1Bh'
    'c3NEaXJlY3Rpb25SDXBhc3NEaXJlY3Rpb24SHwoLaGFuZF9udW1iZXIYAyABKA1SCmhhbmROdW'
    '1iZXISIQoMbWF0Y2hfc2NvcmVzGAQgAygRUgttYXRjaFNjb3JlcxIhCgx0YXJnZXRfc2NvcmUY'
    'BSABKA1SC3RhcmdldFNjb3JlEh8KC2xlYWRlcl9zZWF0GAYgASgNUgpsZWFkZXJTZWF0EhsKCX'
    'R1cm5fc2VhdBgHIAEoDVIIdHVyblNlYXQSNAoFdHJpY2sYCCADKAsyHi5kZWtraS5jYXJkLnYx'
    'LkhlYXJ0c1RyaWNrQ2FyZFIFdHJpY2sSIQoMdHJpY2tfbnVtYmVyGAkgASgNUgt0cmlja051bW'
    'JlchIjCg1oZWFydHNfYnJva2VuGAogASgIUgxoZWFydHNCcm9rZW4SJwoEaGFuZBgLIAMoCzIT'
    'LmRla2tpLmNhcmQudjEuQ2FyZFIEaGFuZBJGCg1jYXJkX2xlZ2FsaXR5GAwgAygLMiEuZGVra2'
    'kuY2FyZC52MS5IZWFydHNDYXJkTGVnYWxpdHlSDGNhcmRMZWdhbGl0eRIdCgpoYW5kX3NpemVz'
    'GA0gAygNUgloYW5kU2l6ZXMSIQoMdGFrZW5fcG9pbnRzGA4gAygRUgt0YWtlblBvaW50cxIhCg'
    'x0YWtlbl9jb3VudHMYDyADKA1SC3Rha2VuQ291bnRzEhYKBnBhc3NlZBgQIAMoCFIGcGFzc2Vk'
    'Eh8KC2hhbmRfc2NvcmVzGBEgAygRUgpoYW5kU2NvcmVzEh0KCm1hdGNoX292ZXIYEiABKAhSCW'
    '1hdGNoT3ZlchIYCgd3aW5uZXJzGBMgAygNUgd3aW5uZXJzEioKEW1vb25fc2hvb3Rlcl9zZWF0'
    'GBQgASgNUg9tb29uU2hvb3RlclNlYXQ=');
