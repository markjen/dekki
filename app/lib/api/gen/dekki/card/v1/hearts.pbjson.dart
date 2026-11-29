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
