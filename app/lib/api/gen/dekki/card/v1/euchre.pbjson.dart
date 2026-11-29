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

@$core.Deprecated('Use euchreRulesDescriptor instead')
const EuchreRules$json = {
  '1': 'EuchreRules',
  '2': [
    {'1': 'target_score', '3': 1, '4': 1, '5': 13, '10': 'targetScore'},
  ],
};

/// Descriptor for `EuchreRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreRulesDescriptor = $convert.base64Decode(
    'CgtFdWNocmVSdWxlcxIhCgx0YXJnZXRfc2NvcmUYASABKA1SC3RhcmdldFNjb3Jl');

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
    {'1': 'go_alone', '3': 2, '4': 1, '5': 8, '10': 'goAlone'},
  ],
};

/// Descriptor for `TrumpChoice`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List trumpChoiceDescriptor = $convert.base64Decode(
    'CgtUcnVtcENob2ljZRInCgRzdWl0GAEgASgOMhMuZGVra2kuY2FyZC52MS5TdWl0UgRzdWl0Eh'
    'kKCGdvX2Fsb25lGAIgASgIUgdnb0Fsb25l');

@$core.Deprecated('Use euchreCommandDescriptor instead')
const EuchreCommand$json = {
  '1': 'EuchreCommand',
  '2': [
    {
      '1': 'choose_trump',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.TrumpChoice',
      '9': 0,
      '10': 'chooseTrump'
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
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `EuchreCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List euchreCommandDescriptor = $convert.base64Decode(
    'Cg1FdWNocmVDb21tYW5kEj8KDGNob29zZV90cnVtcBgBIAEoCzIaLmRla2tpLmNhcmQudjEuVH'
    'J1bXBDaG9pY2VIAFILY2hvb3NlVHJ1bXASMwoJcGFzc190dXJuGAIgASgLMhQuZGVra2kuY2Fy'
    'ZC52MS5FbXB0eUgAUghwYXNzVHVybhIvCgdkaXNjYXJkGAMgASgLMhMuZGVra2kuY2FyZC52MS'
    '5DYXJkSABSB2Rpc2NhcmQSMgoJcGxheV9jYXJkGAQgASgLMhMuZGVra2kuY2FyZC52MS5DYXJk'
    'SABSCHBsYXlDYXJkQggKBmFjdGlvbg==');
