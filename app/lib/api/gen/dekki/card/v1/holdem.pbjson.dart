//
//  Generated code. Do not modify.
//  source: dekki/card/v1/holdem.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use betKindDescriptor instead')
const BetKind$json = {
  '1': 'BetKind',
  '2': [
    {'1': 'BET_KIND_UNSPECIFIED', '2': 0},
    {'1': 'BET_KIND_BLIND', '2': 1},
    {'1': 'BET_KIND_CHECK', '2': 2},
    {'1': 'BET_KIND_CALL', '2': 3},
    {'1': 'BET_KIND_BET', '2': 4},
    {'1': 'BET_KIND_RAISE', '2': 5},
    {'1': 'BET_KIND_FOLD', '2': 6},
    {'1': 'BET_KIND_ALL_IN', '2': 7},
  ],
};

/// Descriptor for `BetKind`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List betKindDescriptor = $convert.base64Decode(
    'CgdCZXRLaW5kEhgKFEJFVF9LSU5EX1VOU1BFQ0lGSUVEEAASEgoOQkVUX0tJTkRfQkxJTkQQAR'
    'ISCg5CRVRfS0lORF9DSEVDSxACEhEKDUJFVF9LSU5EX0NBTEwQAxIQCgxCRVRfS0lORF9CRVQQ'
    'BBISCg5CRVRfS0lORF9SQUlTRRAFEhEKDUJFVF9LSU5EX0ZPTEQQBhITCg9CRVRfS0lORF9BTE'
    'xfSU4QBw==');

@$core.Deprecated('Use holdEmRulesDescriptor instead')
const HoldEmRules$json = {
  '1': 'HoldEmRules',
  '2': [
    {'1': 'small_blind', '3': 1, '4': 1, '5': 4, '10': 'smallBlind'},
    {'1': 'big_blind', '3': 2, '4': 1, '5': 4, '10': 'bigBlind'},
  ],
};

/// Descriptor for `HoldEmRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmRulesDescriptor = $convert.base64Decode(
    'CgtIb2xkRW1SdWxlcxIfCgtzbWFsbF9ibGluZBgBIAEoBFIKc21hbGxCbGluZBIbCgliaWdfYm'
    'xpbmQYAiABKARSCGJpZ0JsaW5k');

@$core.Deprecated('Use potDescriptor instead')
const Pot$json = {
  '1': 'Pot',
  '2': [
    {'1': 'amount', '3': 1, '4': 1, '5': 4, '10': 'amount'},
    {
      '1': 'eligible_member_ids',
      '3': 2,
      '4': 3,
      '5': 9,
      '10': 'eligibleMemberIds'
    },
  ],
};

/// Descriptor for `Pot`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List potDescriptor = $convert.base64Decode(
    'CgNQb3QSFgoGYW1vdW50GAEgASgEUgZhbW91bnQSLgoTZWxpZ2libGVfbWVtYmVyX2lkcxgCIA'
    'MoCVIRZWxpZ2libGVNZW1iZXJJZHM=');

@$core.Deprecated('Use callOptionDescriptor instead')
const CallOption$json = {
  '1': 'CallOption',
  '2': [
    {'1': 'additional_chips', '3': 1, '4': 1, '5': 4, '10': 'additionalChips'},
  ],
};

/// Descriptor for `CallOption`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List callOptionDescriptor = $convert.base64Decode(
    'CgpDYWxsT3B0aW9uEikKEGFkZGl0aW9uYWxfY2hpcHMYASABKARSD2FkZGl0aW9uYWxDaGlwcw'
    '==');

@$core.Deprecated('Use wagerOptionDescriptor instead')
const WagerOption$json = {
  '1': 'WagerOption',
  '2': [
    {'1': 'min_street_total', '3': 1, '4': 1, '5': 4, '10': 'minStreetTotal'},
    {'1': 'max_street_total', '3': 2, '4': 1, '5': 4, '10': 'maxStreetTotal'},
  ],
};

/// Descriptor for `WagerOption`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List wagerOptionDescriptor = $convert.base64Decode(
    'CgtXYWdlck9wdGlvbhIoChBtaW5fc3RyZWV0X3RvdGFsGAEgASgEUg5taW5TdHJlZXRUb3RhbB'
    'IoChBtYXhfc3RyZWV0X3RvdGFsGAIgASgEUg5tYXhTdHJlZXRUb3RhbA==');

@$core.Deprecated('Use allInOptionDescriptor instead')
const AllInOption$json = {
  '1': 'AllInOption',
  '2': [
    {'1': 'street_total', '3': 1, '4': 1, '5': 4, '10': 'streetTotal'},
  ],
};

/// Descriptor for `AllInOption`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List allInOptionDescriptor = $convert.base64Decode(
    'CgtBbGxJbk9wdGlvbhIhCgxzdHJlZXRfdG90YWwYASABKARSC3N0cmVldFRvdGFs');

@$core.Deprecated('Use bettingEventDescriptor instead')
const BettingEvent$json = {
  '1': 'BettingEvent',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {
      '1': 'kind',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.BetKind',
      '10': 'kind'
    },
    {'1': 'additional_chips', '3': 3, '4': 1, '5': 4, '10': 'additionalChips'},
    {'1': 'street_total', '3': 4, '4': 1, '5': 4, '10': 'streetTotal'},
  ],
};

/// Descriptor for `BettingEvent`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bettingEventDescriptor = $convert.base64Decode(
    'CgxCZXR0aW5nRXZlbnQSGwoJbWVtYmVyX2lkGAEgASgJUghtZW1iZXJJZBIqCgRraW5kGAIgAS'
    'gOMhYuZGVra2kuY2FyZC52MS5CZXRLaW5kUgRraW5kEikKEGFkZGl0aW9uYWxfY2hpcHMYAyAB'
    'KARSD2FkZGl0aW9uYWxDaGlwcxIhCgxzdHJlZXRfdG90YWwYBCABKARSC3N0cmVldFRvdGFs');

@$core.Deprecated('Use holdEmCommandDescriptor instead')
const HoldEmCommand$json = {
  '1': 'HoldEmCommand',
  '2': [
    {
      '1': 'check',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'check'
    },
    {
      '1': 'call',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'call'
    },
    {'1': 'wager_to', '3': 3, '4': 1, '5': 4, '9': 0, '10': 'wagerTo'},
    {
      '1': 'fold',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'fold'
    },
    {
      '1': 'all_in',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'allIn'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `HoldEmCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmCommandDescriptor = $convert.base64Decode(
    'Cg1Ib2xkRW1Db21tYW5kEiwKBWNoZWNrGAEgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUg'
    'VjaGVjaxIqCgRjYWxsGAIgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUgRjYWxsEhsKCHdh'
    'Z2VyX3RvGAMgASgESABSB3dhZ2VyVG8SKgoEZm9sZBgEIAEoCzIULmRla2tpLmNhcmQudjEuRW'
    '1wdHlIAFIEZm9sZBItCgZhbGxfaW4YBSABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSBWFs'
    'bEluQggKBmFjdGlvbg==');
