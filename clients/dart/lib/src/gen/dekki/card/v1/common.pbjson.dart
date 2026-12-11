//
//  Generated code. Do not modify.
//  source: dekki/card/v1/common.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use gameDescriptor instead')
const Game$json = {
  '1': 'Game',
  '2': [
    {'1': 'GAME_UNSPECIFIED', '2': 0},
    {'1': 'GAME_TEXAS_HOLD_EM', '2': 1},
    {'1': 'GAME_HEARTS', '2': 2},
    {'1': 'GAME_BIG_TWO', '2': 3},
    {'1': 'GAME_EUCHRE', '2': 4},
  ],
};

/// Descriptor for `Game`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List gameDescriptor = $convert.base64Decode(
    'CgRHYW1lEhQKEEdBTUVfVU5TUEVDSUZJRUQQABIWChJHQU1FX1RFWEFTX0hPTERfRU0QARIPCg'
    'tHQU1FX0hFQVJUUxACEhAKDEdBTUVfQklHX1RXTxADEg8KC0dBTUVfRVVDSFJFEAQ=');

@$core.Deprecated('Use rankDescriptor instead')
const Rank$json = {
  '1': 'Rank',
  '2': [
    {'1': 'RANK_UNSPECIFIED', '2': 0},
    {'1': 'RANK_TWO', '2': 2},
    {'1': 'RANK_THREE', '2': 3},
    {'1': 'RANK_FOUR', '2': 4},
    {'1': 'RANK_FIVE', '2': 5},
    {'1': 'RANK_SIX', '2': 6},
    {'1': 'RANK_SEVEN', '2': 7},
    {'1': 'RANK_EIGHT', '2': 8},
    {'1': 'RANK_NINE', '2': 9},
    {'1': 'RANK_TEN', '2': 10},
    {'1': 'RANK_JACK', '2': 11},
    {'1': 'RANK_QUEEN', '2': 12},
    {'1': 'RANK_KING', '2': 13},
    {'1': 'RANK_ACE', '2': 14},
  ],
};

/// Descriptor for `Rank`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List rankDescriptor = $convert.base64Decode(
    'CgRSYW5rEhQKEFJBTktfVU5TUEVDSUZJRUQQABIMCghSQU5LX1RXTxACEg4KClJBTktfVEhSRU'
    'UQAxINCglSQU5LX0ZPVVIQBBINCglSQU5LX0ZJVkUQBRIMCghSQU5LX1NJWBAGEg4KClJBTktf'
    'U0VWRU4QBxIOCgpSQU5LX0VJR0hUEAgSDQoJUkFOS19OSU5FEAkSDAoIUkFOS19URU4QChINCg'
    'lSQU5LX0pBQ0sQCxIOCgpSQU5LX1FVRUVOEAwSDQoJUkFOS19LSU5HEA0SDAoIUkFOS19BQ0UQ'
    'Dg==');

@$core.Deprecated('Use suitDescriptor instead')
const Suit$json = {
  '1': 'Suit',
  '2': [
    {'1': 'SUIT_UNSPECIFIED', '2': 0},
    {'1': 'SUIT_CLUBS', '2': 1},
    {'1': 'SUIT_DIAMONDS', '2': 2},
    {'1': 'SUIT_HEARTS', '2': 3},
    {'1': 'SUIT_SPADES', '2': 4},
  ],
};

/// Descriptor for `Suit`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List suitDescriptor = $convert.base64Decode(
    'CgRTdWl0EhQKEFNVSVRfVU5TUEVDSUZJRUQQABIOCgpTVUlUX0NMVUJTEAESEQoNU1VJVF9ESU'
    'FNT05EUxACEg8KC1NVSVRfSEVBUlRTEAMSDwoLU1VJVF9TUEFERVMQBA==');

@$core.Deprecated('Use authorityDescriptor instead')
const Authority$json = {
  '1': 'Authority',
  '2': [
    {'1': 'AUTHORITY_UNSPECIFIED', '2': 0},
    {'1': 'AUTHORITY_CLOUD', '2': 1},
    {'1': 'AUTHORITY_LOCAL', '2': 2},
  ],
};

/// Descriptor for `Authority`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List authorityDescriptor = $convert.base64Decode(
    'CglBdXRob3JpdHkSGQoVQVVUSE9SSVRZX1VOU1BFQ0lGSUVEEAASEwoPQVVUSE9SSVRZX0NMT1'
    'VEEAESEwoPQVVUSE9SSVRZX0xPQ0FMEAI=');

@$core.Deprecated('Use phaseDescriptor instead')
const Phase$json = {
  '1': 'Phase',
  '2': [
    {'1': 'PHASE_UNSPECIFIED', '2': 0},
    {'1': 'PHASE_BETWEEN_HANDS', '2': 1},
    {'1': 'PHASE_PLAYING', '2': 2},
    {'1': 'PHASE_ARCHIVED', '2': 3},
  ],
};

/// Descriptor for `Phase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List phaseDescriptor = $convert.base64Decode(
    'CgVQaGFzZRIVChFQSEFTRV9VTlNQRUNJRklFRBAAEhcKE1BIQVNFX0JFVFdFRU5fSEFORFMQAR'
    'IRCg1QSEFTRV9QTEFZSU5HEAISEgoOUEhBU0VfQVJDSElWRUQQAw==');

@$core.Deprecated('Use errorReasonDescriptor instead')
const ErrorReason$json = {
  '1': 'ErrorReason',
  '2': [
    {'1': 'ERROR_REASON_UNSPECIFIED', '2': 0},
    {'1': 'ERROR_REASON_STALE_VERSION', '2': 1},
    {'1': 'ERROR_REASON_NOT_YOUR_TURN', '2': 2},
    {'1': 'ERROR_REASON_ILLEGAL_CARD', '2': 3},
    {'1': 'ERROR_REASON_INVITE_INACTIVE', '2': 4},
    {'1': 'ERROR_REASON_RATE_LIMITED', '2': 5},
    {'1': 'ERROR_REASON_INVALID_PHASE', '2': 6},
    {'1': 'ERROR_REASON_NOT_AUTHORIZED', '2': 7},
    {'1': 'ERROR_REASON_IDEMPOTENCY_CONFLICT', '2': 8},
    {'1': 'ERROR_REASON_ILLEGAL_WAGER', '2': 9},
    {'1': 'ERROR_REASON_AUTHORITY_UNAVAILABLE', '2': 10},
    {'1': 'ERROR_REASON_INVALID_NAME', '2': 11},
    {'1': 'ERROR_REASON_BLOCKED_MEMBER', '2': 12},
  ],
};

/// Descriptor for `ErrorReason`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List errorReasonDescriptor = $convert.base64Decode(
    'CgtFcnJvclJlYXNvbhIcChhFUlJPUl9SRUFTT05fVU5TUEVDSUZJRUQQABIeChpFUlJPUl9SRU'
    'FTT05fU1RBTEVfVkVSU0lPThABEh4KGkVSUk9SX1JFQVNPTl9OT1RfWU9VUl9UVVJOEAISHQoZ'
    'RVJST1JfUkVBU09OX0lMTEVHQUxfQ0FSRBADEiAKHEVSUk9SX1JFQVNPTl9JTlZJVEVfSU5BQ1'
    'RJVkUQBBIdChlFUlJPUl9SRUFTT05fUkFURV9MSU1JVEVEEAUSHgoaRVJST1JfUkVBU09OX0lO'
    'VkFMSURfUEhBU0UQBhIfChtFUlJPUl9SRUFTT05fTk9UX0FVVEhPUklaRUQQBxIlCiFFUlJPUl'
    '9SRUFTT05fSURFTVBPVEVOQ1lfQ09ORkxJQ1QQCBIeChpFUlJPUl9SRUFTT05fSUxMRUdBTF9X'
    'QUdFUhAJEiYKIkVSUk9SX1JFQVNPTl9BVVRIT1JJVFlfVU5BVkFJTEFCTEUQChIdChlFUlJPUl'
    '9SRUFTT05fSU5WQUxJRF9OQU1FEAsSHwobRVJST1JfUkVBU09OX0JMT0NLRURfTUVNQkVSEAw=');

@$core.Deprecated('Use cardDescriptor instead')
const Card$json = {
  '1': 'Card',
  '2': [
    {
      '1': 'rank',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Rank',
      '10': 'rank'
    },
    {
      '1': 'suit',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '10': 'suit'
    },
  ],
};

/// Descriptor for `Card`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List cardDescriptor = $convert.base64Decode(
    'CgRDYXJkEicKBHJhbmsYASABKA4yEy5kZWtraS5jYXJkLnYxLlJhbmtSBHJhbmsSJwoEc3VpdB'
    'gCIAEoDjITLmRla2tpLmNhcmQudjEuU3VpdFIEc3VpdA==');

@$core.Deprecated('Use cardListDescriptor instead')
const CardList$json = {
  '1': 'CardList',
  '2': [
    {
      '1': 'cards',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'cards'
    },
  ],
};

/// Descriptor for `CardList`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List cardListDescriptor = $convert.base64Decode(
    'CghDYXJkTGlzdBIpCgVjYXJkcxgBIAMoCzITLmRla2tpLmNhcmQudjEuQ2FyZFIFY2FyZHM=');

@$core.Deprecated('Use emptyDescriptor instead')
const Empty$json = {
  '1': 'Empty',
};

/// Descriptor for `Empty`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List emptyDescriptor =
    $convert.base64Decode('CgVFbXB0eQ==');

@$core.Deprecated('Use memberAmountDescriptor instead')
const MemberAmount$json = {
  '1': 'MemberAmount',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {'1': 'amount', '3': 2, '4': 1, '5': 4, '10': 'amount'},
  ],
};

/// Descriptor for `MemberAmount`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List memberAmountDescriptor = $convert.base64Decode(
    'CgxNZW1iZXJBbW91bnQSGwoJbWVtYmVyX2lkGAEgASgJUghtZW1iZXJJZBIWCgZhbW91bnQYAi'
    'ABKARSBmFtb3VudA==');

@$core.Deprecated('Use gameScoreDescriptor instead')
const GameScore$json = {
  '1': 'GameScore',
  '2': [
    {'1': 'member_ids', '3': 1, '4': 3, '5': 9, '10': 'memberIds'},
    {'1': 'points', '3': 2, '4': 1, '5': 18, '10': 'points'},
  ],
};

/// Descriptor for `GameScore`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List gameScoreDescriptor = $convert.base64Decode(
    'CglHYW1lU2NvcmUSHQoKbWVtYmVyX2lkcxgBIAMoCVIJbWVtYmVySWRzEhYKBnBvaW50cxgCIA'
    'EoElIGcG9pbnRz');

@$core.Deprecated('Use playedCardsDescriptor instead')
const PlayedCards$json = {
  '1': 'PlayedCards',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {
      '1': 'cards',
      '3': 2,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'cards'
    },
  ],
};

/// Descriptor for `PlayedCards`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List playedCardsDescriptor = $convert.base64Decode(
    'CgtQbGF5ZWRDYXJkcxIbCgltZW1iZXJfaWQYASABKAlSCG1lbWJlcklkEikKBWNhcmRzGAIgAy'
    'gLMhMuZGVra2kuY2FyZC52MS5DYXJkUgVjYXJkcw==');

@$core.Deprecated('Use cardSelectionDescriptor instead')
const CardSelection$json = {
  '1': 'CardSelection',
  '2': [
    {
      '1': 'eligible_cards',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'eligibleCards'
    },
    {'1': 'min_cards', '3': 2, '4': 1, '5': 13, '10': 'minCards'},
    {'1': 'max_cards', '3': 3, '4': 1, '5': 13, '10': 'maxCards'},
  ],
};

/// Descriptor for `CardSelection`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List cardSelectionDescriptor = $convert.base64Decode(
    'Cg1DYXJkU2VsZWN0aW9uEjoKDmVsaWdpYmxlX2NhcmRzGAEgAygLMhMuZGVra2kuY2FyZC52MS'
    '5DYXJkUg1lbGlnaWJsZUNhcmRzEhsKCW1pbl9jYXJkcxgCIAEoDVIIbWluQ2FyZHMSGwoJbWF4'
    'X2NhcmRzGAMgASgNUghtYXhDYXJkcw==');

@$core.Deprecated('Use errorInfoDescriptor instead')
const ErrorInfo$json = {
  '1': 'ErrorInfo',
  '2': [
    {
      '1': 'reason',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.ErrorReason',
      '10': 'reason'
    },
    {'1': 'domain', '3': 2, '4': 1, '5': 9, '10': 'domain'},
    {
      '1': 'metadata',
      '3': 3,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.ErrorInfo.MetadataEntry',
      '10': 'metadata'
    },
  ],
  '3': [ErrorInfo_MetadataEntry$json],
};

@$core.Deprecated('Use errorInfoDescriptor instead')
const ErrorInfo_MetadataEntry$json = {
  '1': 'MetadataEntry',
  '2': [
    {'1': 'key', '3': 1, '4': 1, '5': 9, '10': 'key'},
    {'1': 'value', '3': 2, '4': 1, '5': 9, '10': 'value'},
  ],
  '7': {'7': true},
};

/// Descriptor for `ErrorInfo`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List errorInfoDescriptor = $convert.base64Decode(
    'CglFcnJvckluZm8SMgoGcmVhc29uGAEgASgOMhouZGVra2kuY2FyZC52MS5FcnJvclJlYXNvbl'
    'IGcmVhc29uEhYKBmRvbWFpbhgCIAEoCVIGZG9tYWluEkIKCG1ldGFkYXRhGAMgAygLMiYuZGVr'
    'a2kuY2FyZC52MS5FcnJvckluZm8uTWV0YWRhdGFFbnRyeVIIbWV0YWRhdGEaOwoNTWV0YWRhdG'
    'FFbnRyeRIQCgNrZXkYASABKAlSA2tleRIUCgV2YWx1ZRgCIAEoCVIFdmFsdWU6AjgB');
