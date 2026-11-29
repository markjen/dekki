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

@$core.Deprecated('Use bigTwoRulesDescriptor instead')
const BigTwoRules$json = {
  '1': 'BigTwoRules',
};

/// Descriptor for `BigTwoRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bigTwoRulesDescriptor =
    $convert.base64Decode('CgtCaWdUd29SdWxlcw==');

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
