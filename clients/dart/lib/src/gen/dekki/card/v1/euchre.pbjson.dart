//
//  Generated code. Do not modify.
//  source: dekki/card/v1/euchre.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use euchrePhaseDescriptor instead')
const EuchrePhase$json = {
  '1': 'EuchrePhase',
  '2': [
    {'1': 'EUCHRE_PHASE_UNSPECIFIED', '2': 0},
    {'1': 'EUCHRE_PHASE_BID_ROUND_ONE', '2': 1},
    {'1': 'EUCHRE_PHASE_BID_ROUND_TWO', '2': 2},
    {'1': 'EUCHRE_PHASE_DEALER_DISCARD', '2': 3},
    {'1': 'EUCHRE_PHASE_DECLARE_ALONE', '2': 4},
    {'1': 'EUCHRE_PHASE_PLAY', '2': 5},
    {'1': 'EUCHRE_PHASE_COMPLETE', '2': 6},
    {'1': 'EUCHRE_PHASE_DECLARE_DEFEND_ALONE', '2': 7},
  ],
};

/// Descriptor for `EuchrePhase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List euchrePhaseDescriptor = $convert.base64Decode(
    'CgtFdWNocmVQaGFzZRIcChhFVUNIUkVfUEhBU0VfVU5TUEVDSUZJRUQQABIeChpFVUNIUkVfUE'
    'hBU0VfQklEX1JPVU5EX09ORRABEh4KGkVVQ0hSRV9QSEFTRV9CSURfUk9VTkRfVFdPEAISHwob'
    'RVVDSFJFX1BIQVNFX0RFQUxFUl9ESVNDQVJEEAMSHgoaRVVDSFJFX1BIQVNFX0RFQ0xBUkVfQU'
    'xPTkUQBBIVChFFVUNIUkVfUEhBU0VfUExBWRAFEhkKFUVVQ0hSRV9QSEFTRV9DT01QTEVURRAG'
    'EiUKIUVVQ0hSRV9QSEFTRV9ERUNMQVJFX0RFRkVORF9BTE9ORRAH');

@$core.Deprecated('Use euchreRulesDescriptor instead')
const EuchreRules$json = {
  '1': 'EuchreRules',
  '2': [
    {'1': 'target_score', '3': 1, '4': 1, '5': 13, '10': 'targetScore'},
    {'1': 'stick_the_dealer', '3': 2, '4': 1, '5': 8, '10': 'stickTheDealer'},
    {
      '1': 'allow_defend_alone',
      '3': 3,
      '4': 1,
      '5': 8,
      '10': 'allowDefendAlone'
    },
  ],
};

/// Descriptor for `EuchreRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreRulesDescriptor = $convert.base64Decode(
    'CgtFdWNocmVSdWxlcxIhCgx0YXJnZXRfc2NvcmUYASABKA1SC3RhcmdldFNjb3JlEigKEHN0aW'
    'NrX3RoZV9kZWFsZXIYAiABKAhSDnN0aWNrVGhlRGVhbGVyEiwKEmFsbG93X2RlZmVuZF9hbG9u'
    'ZRgDIAEoCFIQYWxsb3dEZWZlbmRBbG9uZQ==');

@$core.Deprecated('Use trumpOptionsDescriptor instead')
const TrumpOptions$json = {
  '1': 'TrumpOptions',
  '2': [
    {
      '1': 'eligible_suits',
      '3': 1,
      '4': 3,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '10': 'eligibleSuits'
    },
    {'1': 'may_go_alone', '3': 2, '4': 1, '5': 8, '10': 'mayGoAlone'},
  ],
};

/// Descriptor for `TrumpOptions`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List trumpOptionsDescriptor = $convert.base64Decode(
    'CgxUcnVtcE9wdGlvbnMSOgoOZWxpZ2libGVfc3VpdHMYASADKA4yEy5kZWtraS5jYXJkLnYxLl'
    'N1aXRSDWVsaWdpYmxlU3VpdHMSIAoMbWF5X2dvX2Fsb25lGAIgASgIUgptYXlHb0Fsb25l');

@$core.Deprecated('Use trumpChoiceDescriptor instead')
const TrumpChoice$json = {
  '1': 'TrumpChoice',
  '2': [
    {
      '1': 'suit',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '10': 'suit'
    },
  ],
};

/// Descriptor for `TrumpChoice`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List trumpChoiceDescriptor = $convert.base64Decode(
    'CgtUcnVtcENob2ljZRInCgRzdWl0GAEgASgOMhMuZGVra2kuY2FyZC52MS5TdWl0UgRzdWl0');

@$core.Deprecated('Use euchreCommandDescriptor instead')
const EuchreCommand$json = {
  '1': 'EuchreCommand',
  '2': [
    {
      '1': 'order_up',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'orderUp'
    },
    {
      '1': 'pass',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'pass'
    },
    {
      '1': 'discard',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '9': 0,
      '10': 'discard'
    },
    {
      '1': 'play_card',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '9': 0,
      '10': 'playCard'
    },
    {
      '1': 'name_trump',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.TrumpChoice',
      '9': 0,
      '10': 'nameTrump'
    },
    {
      '1': 'go_alone',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'goAlone'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `EuchreCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreCommandDescriptor = $convert.base64Decode(
    'Cg1FdWNocmVDb21tYW5kEjEKCG9yZGVyX3VwGAEgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eU'
    'gAUgdvcmRlclVwEioKBHBhc3MYAiABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSBHBhc3MS'
    'LwoHZGlzY2FyZBgDIAEoCzITLmRla2tpLmNhcmQudjEuQ2FyZEgAUgdkaXNjYXJkEjIKCXBsYX'
    'lfY2FyZBgEIAEoCzITLmRla2tpLmNhcmQudjEuQ2FyZEgAUghwbGF5Q2FyZBI7CgpuYW1lX3Ry'
    'dW1wGAUgASgLMhouZGVra2kuY2FyZC52MS5UcnVtcENob2ljZUgAUgluYW1lVHJ1bXASMQoIZ2'
    '9fYWxvbmUYBiABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSB2dvQWxvbmVCCAoGYWN0aW9u');

@$core.Deprecated('Use euchreHandCardDescriptor instead')
const EuchreHandCard$json = {
  '1': 'EuchreHandCard',
  '2': [
    {
      '1': 'card',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'card'
    },
    {'1': 'is_left_bower', '3': 2, '4': 1, '5': 8, '10': 'isLeftBower'},
    {'1': 'counts_as_trump', '3': 3, '4': 1, '5': 8, '10': 'countsAsTrump'},
  ],
};

/// Descriptor for `EuchreHandCard`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreHandCardDescriptor = $convert.base64Decode(
    'Cg5FdWNocmVIYW5kQ2FyZBInCgRjYXJkGAEgASgLMhMuZGVra2kuY2FyZC52MS5DYXJkUgRjYX'
    'JkEiIKDWlzX2xlZnRfYm93ZXIYAiABKAhSC2lzTGVmdEJvd2VyEiYKD2NvdW50c19hc190cnVt'
    'cBgDIAEoCFINY291bnRzQXNUcnVtcA==');

@$core.Deprecated('Use euchreLegalMoveDescriptor instead')
const EuchreLegalMove$json = {
  '1': 'EuchreLegalMove',
  '2': [
    {
      '1': 'command',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.EuchreCommand',
      '10': 'command'
    },
    {'1': 'explanation', '3': 2, '4': 1, '5': 9, '10': 'explanation'},
  ],
};

/// Descriptor for `EuchreLegalMove`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreLegalMoveDescriptor = $convert.base64Decode(
    'Cg9FdWNocmVMZWdhbE1vdmUSNgoHY29tbWFuZBgBIAEoCzIcLmRla2tpLmNhcmQudjEuRXVjaH'
    'JlQ29tbWFuZFIHY29tbWFuZBIgCgtleHBsYW5hdGlvbhgCIAEoCVILZXhwbGFuYXRpb24=');

@$core.Deprecated('Use euchreViewDescriptor instead')
const EuchreView$json = {
  '1': 'EuchreView',
  '2': [
    {
      '1': 'phase',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.EuchrePhase',
      '10': 'phase'
    },
    {
      '1': 'trump',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '10': 'trump'
    },
    {
      '1': 'upcard',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '9': 0,
      '10': 'upcard',
      '17': true
    },
    {'1': 'dealer_seat', '3': 4, '4': 1, '5': 13, '10': 'dealerSeat'},
    {'1': 'turn_seat', '3': 5, '4': 1, '5': 13, '10': 'turnSeat'},
    {'1': 'maker_seat', '3': 6, '4': 1, '5': 13, '10': 'makerSeat'},
    {'1': 'alone_seat', '3': 7, '4': 1, '5': 13, '10': 'aloneSeat'},
    {
      '1': 'hand',
      '3': 8,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.EuchreHandCard',
      '10': 'hand'
    },
    {
      '1': 'current_trick',
      '3': 9,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'currentTrick'
    },
    {'1': 'team_tricks', '3': 10, '4': 3, '5': 13, '10': 'teamTricks'},
    {'1': 'hand_points', '3': 11, '4': 3, '5': 13, '10': 'handPoints'},
    {'1': 'target_score', '3': 12, '4': 1, '5': 13, '10': 'targetScore'},
    {
      '1': 'legal_moves',
      '3': 13,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.EuchreLegalMove',
      '10': 'legalMoves'
    },
    {'1': 'thrown_in', '3': 14, '4': 1, '5': 8, '10': 'thrownIn'},
    {
      '1': 'defend_alone_seat',
      '3': 15,
      '4': 1,
      '5': 13,
      '10': 'defendAloneSeat'
    },
  ],
  '8': [
    {'1': '_upcard'},
  ],
};

/// Descriptor for `EuchreView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreViewDescriptor = $convert.base64Decode(
    'CgpFdWNocmVWaWV3EjAKBXBoYXNlGAEgASgOMhouZGVra2kuY2FyZC52MS5FdWNocmVQaGFzZV'
    'IFcGhhc2USKQoFdHJ1bXAYAiABKA4yEy5kZWtraS5jYXJkLnYxLlN1aXRSBXRydW1wEjAKBnVw'
    'Y2FyZBgDIAEoCzITLmRla2tpLmNhcmQudjEuQ2FyZEgAUgZ1cGNhcmSIAQESHwoLZGVhbGVyX3'
    'NlYXQYBCABKA1SCmRlYWxlclNlYXQSGwoJdHVybl9zZWF0GAUgASgNUgh0dXJuU2VhdBIdCgpt'
    'YWtlcl9zZWF0GAYgASgNUgltYWtlclNlYXQSHQoKYWxvbmVfc2VhdBgHIAEoDVIJYWxvbmVTZW'
    'F0EjEKBGhhbmQYCCADKAsyHS5kZWtraS5jYXJkLnYxLkV1Y2hyZUhhbmRDYXJkUgRoYW5kEjgK'
    'DWN1cnJlbnRfdHJpY2sYCSADKAsyEy5kZWtraS5jYXJkLnYxLkNhcmRSDGN1cnJlbnRUcmljax'
    'IfCgt0ZWFtX3RyaWNrcxgKIAMoDVIKdGVhbVRyaWNrcxIfCgtoYW5kX3BvaW50cxgLIAMoDVIK'
    'aGFuZFBvaW50cxIhCgx0YXJnZXRfc2NvcmUYDCABKA1SC3RhcmdldFNjb3JlEj8KC2xlZ2FsX2'
    '1vdmVzGA0gAygLMh4uZGVra2kuY2FyZC52MS5FdWNocmVMZWdhbE1vdmVSCmxlZ2FsTW92ZXMS'
    'GwoJdGhyb3duX2luGA4gASgIUgh0aHJvd25JbhIqChFkZWZlbmRfYWxvbmVfc2VhdBgPIAEoDV'
    'IPZGVmZW5kQWxvbmVTZWF0QgkKB191cGNhcmQ=');
