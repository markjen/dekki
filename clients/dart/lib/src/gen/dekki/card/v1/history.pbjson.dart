//
//  Generated code. Do not modify.
//  source: dekki/card/v1/history.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use handOutcomeDescriptor instead')
const HandOutcome$json = {
  '1': 'HandOutcome',
  '2': [
    {'1': 'HAND_OUTCOME_UNSPECIFIED', '2': 0},
    {'1': 'HAND_OUTCOME_PLAYED', '2': 1},
    {'1': 'HAND_OUTCOME_VOID', '2': 2},
  ],
};

/// Descriptor for `HandOutcome`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List handOutcomeDescriptor = $convert.base64Decode(
    'CgtIYW5kT3V0Y29tZRIcChhIQU5EX09VVENPTUVfVU5TUEVDSUZJRUQQABIXChNIQU5EX09VVE'
    'NPTUVfUExBWUVEEAESFQoRSEFORF9PVVRDT01FX1ZPSUQQAg==');

@$core.Deprecated('Use chipEntryKindDescriptor instead')
const ChipEntryKind$json = {
  '1': 'ChipEntryKind',
  '2': [
    {'1': 'CHIP_ENTRY_KIND_UNSPECIFIED', '2': 0},
    {'1': 'CHIP_ENTRY_KIND_HOST_ADJUSTMENT', '2': 1},
    {'1': 'CHIP_ENTRY_KIND_CONTRIBUTION', '2': 2},
    {'1': 'CHIP_ENTRY_KIND_AWARD', '2': 3},
    {'1': 'CHIP_ENTRY_KIND_REFUND', '2': 4},
  ],
};

/// Descriptor for `ChipEntryKind`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List chipEntryKindDescriptor = $convert.base64Decode(
    'Cg1DaGlwRW50cnlLaW5kEh8KG0NISVBfRU5UUllfS0lORF9VTlNQRUNJRklFRBAAEiMKH0NISV'
    'BfRU5UUllfS0lORF9IT1NUX0FESlVTVE1FTlQQARIgChxDSElQX0VOVFJZX0tJTkRfQ09OVFJJ'
    'QlVUSU9OEAISGQoVQ0hJUF9FTlRSWV9LSU5EX0FXQVJEEAMSGgoWQ0hJUF9FTlRSWV9LSU5EX1'
    'JFRlVORBAE');

@$core.Deprecated('Use readEventsRequestDescriptor instead')
const ReadEventsRequest$json = {
  '1': 'ReadEventsRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'after_cursor', '3': 2, '4': 1, '5': 4, '10': 'afterCursor'},
    {'1': 'limit', '3': 3, '4': 1, '5': 13, '10': 'limit'},
  ],
};

/// Descriptor for `ReadEventsRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List readEventsRequestDescriptor = $convert.base64Decode(
    'ChFSZWFkRXZlbnRzUmVxdWVzdBIdCgpzZXNzaW9uX2lkGAEgASgJUglzZXNzaW9uSWQSIQoMYW'
    'Z0ZXJfY3Vyc29yGAIgASgEUgthZnRlckN1cnNvchIUCgVsaW1pdBgDIAEoDVIFbGltaXQ=');

@$core.Deprecated('Use readEventsResponseDescriptor instead')
const ReadEventsResponse$json = {
  '1': 'ReadEventsResponse',
  '2': [
    {
      '1': 'events',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.EventView',
      '10': 'events'
    },
    {'1': 'next_cursor', '3': 2, '4': 1, '5': 4, '10': 'nextCursor'},
    {'1': 'has_more', '3': 3, '4': 1, '5': 8, '10': 'hasMore'},
    {
      '1': 'reset_snapshot',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'resetSnapshot'
    },
    {
      '1': 'head_view',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'headView'
    },
  ],
};

/// Descriptor for `ReadEventsResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List readEventsResponseDescriptor = $convert.base64Decode(
    'ChJSZWFkRXZlbnRzUmVzcG9uc2USMAoGZXZlbnRzGAEgAygLMhguZGVra2kuY2FyZC52MS5Fdm'
    'VudFZpZXdSBmV2ZW50cxIfCgtuZXh0X2N1cnNvchgCIAEoBFIKbmV4dEN1cnNvchIZCghoYXNf'
    'bW9yZRgDIAEoCFIHaGFzTW9yZRJBCg5yZXNldF9zbmFwc2hvdBgEIAEoCzIaLmRla2tpLmNhcm'
    'QudjEuU2Vzc2lvblZpZXdSDXJlc2V0U25hcHNob3QSNwoJaGVhZF92aWV3GAUgASgLMhouZGVr'
    'a2kuY2FyZC52MS5TZXNzaW9uVmlld1IIaGVhZFZpZXc=');

@$core.Deprecated('Use eventViewDescriptor instead')
const EventView$json = {
  '1': 'EventView',
  '2': [
    {'1': 'cursor', '3': 1, '4': 1, '5': 4, '10': 'cursor'},
    {'1': 'state_version', '3': 2, '4': 1, '5': 4, '10': 'stateVersion'},
    {
      '1': 'hand_id',
      '3': 3,
      '4': 1,
      '5': 9,
      '9': 1,
      '10': 'handId',
      '17': true
    },
    {
      '1': 'game_selected',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameSelected',
      '9': 0,
      '10': 'gameSelected'
    },
    {
      '1': 'hand_started',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HandStarted',
      '9': 0,
      '10': 'handStarted'
    },
    {
      '1': 'cards_dealt',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardsDealt',
      '9': 0,
      '10': 'cardsDealt'
    },
    {
      '1': 'cards_played',
      '3': 7,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.PlayedCards',
      '9': 0,
      '10': 'cardsPlayed'
    },
    {
      '1': 'wager',
      '3': 8,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.BettingEvent',
      '9': 0,
      '10': 'wager'
    },
    {
      '1': 'hand_completed',
      '3': 9,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HandCompleted',
      '9': 0,
      '10': 'handCompleted'
    },
    {
      '1': 'chip_entry',
      '3': 10,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.ChipEntry',
      '9': 0,
      '10': 'chipEntry'
    },
    {
      '1': 'session_changed',
      '3': 11,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionChanged',
      '9': 0,
      '10': 'sessionChanged'
    },
    {
      '1': 'board_revealed',
      '3': 12,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '9': 0,
      '10': 'boardRevealed'
    },
    {
      '1': 'rule_progress',
      '3': 13,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.RuleProgress',
      '9': 0,
      '10': 'ruleProgress'
    },
    {
      '1': 'cards_revealed',
      '3': 14,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardsRevealed',
      '9': 0,
      '10': 'cardsRevealed'
    },
    {
      '1': 'private_card_move',
      '3': 15,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.PrivateCardMove',
      '9': 0,
      '10': 'privateCardMove'
    },
  ],
  '8': [
    {'1': 'event'},
    {'1': '_hand_id'},
  ],
};

/// Descriptor for `EventView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List eventViewDescriptor = $convert.base64Decode(
    'CglFdmVudFZpZXcSFgoGY3Vyc29yGAEgASgEUgZjdXJzb3ISIwoNc3RhdGVfdmVyc2lvbhgCIA'
    'EoBFIMc3RhdGVWZXJzaW9uEhwKB2hhbmRfaWQYAyABKAlIAVIGaGFuZElkiAEBEkIKDWdhbWVf'
    'c2VsZWN0ZWQYBCABKAsyGy5kZWtraS5jYXJkLnYxLkdhbWVTZWxlY3RlZEgAUgxnYW1lU2VsZW'
    'N0ZWQSPwoMaGFuZF9zdGFydGVkGAUgASgLMhouZGVra2kuY2FyZC52MS5IYW5kU3RhcnRlZEgA'
    'UgtoYW5kU3RhcnRlZBI8CgtjYXJkc19kZWFsdBgGIAEoCzIZLmRla2tpLmNhcmQudjEuQ2FyZH'
    'NEZWFsdEgAUgpjYXJkc0RlYWx0Ej8KDGNhcmRzX3BsYXllZBgHIAEoCzIaLmRla2tpLmNhcmQu'
    'djEuUGxheWVkQ2FyZHNIAFILY2FyZHNQbGF5ZWQSMwoFd2FnZXIYCCABKAsyGy5kZWtraS5jYX'
    'JkLnYxLkJldHRpbmdFdmVudEgAUgV3YWdlchJFCg5oYW5kX2NvbXBsZXRlZBgJIAEoCzIcLmRl'
    'a2tpLmNhcmQudjEuSGFuZENvbXBsZXRlZEgAUg1oYW5kQ29tcGxldGVkEjkKCmNoaXBfZW50cn'
    'kYCiABKAsyGC5kZWtraS5jYXJkLnYxLkNoaXBFbnRyeUgAUgljaGlwRW50cnkSSAoPc2Vzc2lv'
    'bl9jaGFuZ2VkGAsgASgLMh0uZGVra2kuY2FyZC52MS5TZXNzaW9uQ2hhbmdlZEgAUg5zZXNzaW'
    '9uQ2hhbmdlZBJACg5ib2FyZF9yZXZlYWxlZBgMIAEoCzIXLmRla2tpLmNhcmQudjEuQ2FyZExp'
    'c3RIAFINYm9hcmRSZXZlYWxlZBJCCg1ydWxlX3Byb2dyZXNzGA0gASgLMhsuZGVra2kuY2FyZC'
    '52MS5SdWxlUHJvZ3Jlc3NIAFIMcnVsZVByb2dyZXNzEkUKDmNhcmRzX3JldmVhbGVkGA4gASgL'
    'MhwuZGVra2kuY2FyZC52MS5DYXJkc1JldmVhbGVkSABSDWNhcmRzUmV2ZWFsZWQSTAoRcHJpdm'
    'F0ZV9jYXJkX21vdmUYDyABKAsyHi5kZWtraS5jYXJkLnYxLlByaXZhdGVDYXJkTW92ZUgAUg9w'
    'cml2YXRlQ2FyZE1vdmVCBwoFZXZlbnRCCgoIX2hhbmRfaWQ=');

@$core.Deprecated('Use gameSelectedDescriptor instead')
const GameSelected$json = {
  '1': 'GameSelected',
  '2': [
    {
      '1': 'rules',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'rules'
    },
    {'1': 'game_run_id', '3': 2, '4': 1, '5': 9, '10': 'gameRunId'},
  ],
};

/// Descriptor for `GameSelected`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List gameSelectedDescriptor = $convert.base64Decode(
    'CgxHYW1lU2VsZWN0ZWQSLgoFcnVsZXMYASABKAsyGC5kZWtraS5jYXJkLnYxLkdhbWVSdWxlc1'
    'IFcnVsZXMSHgoLZ2FtZV9ydW5faWQYAiABKAlSCWdhbWVSdW5JZA==');

@$core.Deprecated('Use privateCardMoveDescriptor instead')
const PrivateCardMove$json = {
  '1': 'PrivateCardMove',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {
      '1': 'recipient_member_id',
      '3': 2,
      '4': 1,
      '5': 9,
      '9': 0,
      '10': 'recipientMemberId',
      '17': true
    },
    {'1': 'count', '3': 3, '4': 1, '5': 13, '10': 'count'},
    {
      '1': 'visible_cards',
      '3': 4,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'visibleCards'
    },
  ],
  '8': [
    {'1': '_recipient_member_id'},
  ],
};

/// Descriptor for `PrivateCardMove`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List privateCardMoveDescriptor = $convert.base64Decode(
    'Cg9Qcml2YXRlQ2FyZE1vdmUSGwoJbWVtYmVyX2lkGAEgASgJUghtZW1iZXJJZBIzChNyZWNpcG'
    'llbnRfbWVtYmVyX2lkGAIgASgJSABSEXJlY2lwaWVudE1lbWJlcklkiAEBEhQKBWNvdW50GAMg'
    'ASgNUgVjb3VudBI4Cg12aXNpYmxlX2NhcmRzGAQgAygLMhMuZGVra2kuY2FyZC52MS5DYXJkUg'
    'x2aXNpYmxlQ2FyZHNCFgoUX3JlY2lwaWVudF9tZW1iZXJfaWQ=');

@$core.Deprecated('Use handStartedDescriptor instead')
const HandStarted$json = {
  '1': 'HandStarted',
  '2': [
    {
      '1': 'rules',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'rules'
    },
    {
      '1': 'shuffle_commitment',
      '3': 2,
      '4': 1,
      '5': 12,
      '10': 'shuffleCommitment'
    },
  ],
};

/// Descriptor for `HandStarted`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List handStartedDescriptor = $convert.base64Decode(
    'CgtIYW5kU3RhcnRlZBIuCgVydWxlcxgBIAEoCzIYLmRla2tpLmNhcmQudjEuR2FtZVJ1bGVzUg'
    'VydWxlcxItChJzaHVmZmxlX2NvbW1pdG1lbnQYAiABKAxSEXNodWZmbGVDb21taXRtZW50');

@$core.Deprecated('Use cardsDealtDescriptor instead')
const CardsDealt$json = {
  '1': 'CardsDealt',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {'1': 'count', '3': 2, '4': 1, '5': 13, '10': 'count'},
    {
      '1': 'visible_cards',
      '3': 3,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'visibleCards'
    },
  ],
};

/// Descriptor for `CardsDealt`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List cardsDealtDescriptor = $convert.base64Decode(
    'CgpDYXJkc0RlYWx0EhsKCW1lbWJlcl9pZBgBIAEoCVIIbWVtYmVySWQSFAoFY291bnQYAiABKA'
    '1SBWNvdW50EjgKDXZpc2libGVfY2FyZHMYAyADKAsyEy5kZWtraS5jYXJkLnYxLkNhcmRSDHZp'
    'c2libGVDYXJkcw==');

@$core.Deprecated('Use cardsRevealedDescriptor instead')
const CardsRevealed$json = {
  '1': 'CardsRevealed',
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

/// Descriptor for `CardsRevealed`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List cardsRevealedDescriptor = $convert.base64Decode(
    'Cg1DYXJkc1JldmVhbGVkEhsKCW1lbWJlcl9pZBgBIAEoCVIIbWVtYmVySWQSKQoFY2FyZHMYAi'
    'ADKAsyEy5kZWtraS5jYXJkLnYxLkNhcmRSBWNhcmRz');

@$core.Deprecated('Use ruleProgressDescriptor instead')
const RuleProgress$json = {
  '1': 'RuleProgress',
  '2': [
    {'1': 'stage', '3': 1, '4': 1, '5': 9, '10': 'stage'},
    {
      '1': 'acting_member_id',
      '3': 2,
      '4': 1,
      '5': 9,
      '9': 0,
      '10': 'actingMemberId',
      '17': true
    },
    {
      '1': 'trump',
      '3': 3,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Suit',
      '9': 1,
      '10': 'trump',
      '17': true
    },
  ],
  '8': [
    {'1': '_acting_member_id'},
    {'1': '_trump'},
  ],
};

/// Descriptor for `RuleProgress`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List ruleProgressDescriptor = $convert.base64Decode(
    'CgxSdWxlUHJvZ3Jlc3MSFAoFc3RhZ2UYASABKAlSBXN0YWdlEi0KEGFjdGluZ19tZW1iZXJfaW'
    'QYAiABKAlIAFIOYWN0aW5nTWVtYmVySWSIAQESLgoFdHJ1bXAYAyABKA4yEy5kZWtraS5jYXJk'
    'LnYxLlN1aXRIAVIFdHJ1bXCIAQFCEwoRX2FjdGluZ19tZW1iZXJfaWRCCAoGX3RydW1w');

@$core.Deprecated('Use sessionChangedDescriptor instead')
const SessionChanged$json = {
  '1': 'SessionChanged',
};

/// Descriptor for `SessionChanged`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List sessionChangedDescriptor =
    $convert.base64Decode('Cg5TZXNzaW9uQ2hhbmdlZA==');

@$core.Deprecated('Use handCompletedDescriptor instead')
const HandCompleted$json = {
  '1': 'HandCompleted',
  '2': [
    {
      '1': 'summary',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HandSummary',
      '10': 'summary'
    },
  ],
};

/// Descriptor for `HandCompleted`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List handCompletedDescriptor = $convert.base64Decode(
    'Cg1IYW5kQ29tcGxldGVkEjQKB3N1bW1hcnkYASABKAsyGi5kZWtraS5jYXJkLnYxLkhhbmRTdW'
    '1tYXJ5UgdzdW1tYXJ5');

@$core.Deprecated('Use handSummaryDescriptor instead')
const HandSummary$json = {
  '1': 'HandSummary',
  '2': [
    {'1': 'hand_id', '3': 1, '4': 1, '5': 9, '10': 'handId'},
    {'1': 'hand_number', '3': 2, '4': 1, '5': 4, '10': 'handNumber'},
    {
      '1': 'rules',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'rules'
    },
    {
      '1': 'outcome',
      '3': 4,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.HandOutcome',
      '10': 'outcome'
    },
    {
      '1': 'awards',
      '3': 5,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.MemberAmount',
      '10': 'awards'
    },
    {
      '1': 'scores',
      '3': 6,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.GameScore',
      '10': 'scores'
    },
    {'1': 'game_run_id', '3': 7, '4': 1, '5': 9, '10': 'gameRunId'},
    {
      '1': 'completed_at_unix_ms',
      '3': 8,
      '4': 1,
      '5': 4,
      '10': 'completedAtUnixMs'
    },
  ],
};

/// Descriptor for `HandSummary`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List handSummaryDescriptor = $convert.base64Decode(
    'CgtIYW5kU3VtbWFyeRIXCgdoYW5kX2lkGAEgASgJUgZoYW5kSWQSHwoLaGFuZF9udW1iZXIYAi'
    'ABKARSCmhhbmROdW1iZXISLgoFcnVsZXMYAyABKAsyGC5kZWtraS5jYXJkLnYxLkdhbWVSdWxl'
    'c1IFcnVsZXMSNAoHb3V0Y29tZRgEIAEoDjIaLmRla2tpLmNhcmQudjEuSGFuZE91dGNvbWVSB2'
    '91dGNvbWUSMwoGYXdhcmRzGAUgAygLMhsuZGVra2kuY2FyZC52MS5NZW1iZXJBbW91bnRSBmF3'
    'YXJkcxIwCgZzY29yZXMYBiADKAsyGC5kZWtraS5jYXJkLnYxLkdhbWVTY29yZVIGc2NvcmVzEh'
    '4KC2dhbWVfcnVuX2lkGAcgASgJUglnYW1lUnVuSWQSLwoUY29tcGxldGVkX2F0X3VuaXhfbXMY'
    'CCABKARSEWNvbXBsZXRlZEF0VW5peE1z');

@$core.Deprecated('Use chipEntryDescriptor instead')
const ChipEntry$json = {
  '1': 'ChipEntry',
  '2': [
    {'1': 'entry_id', '3': 1, '4': 1, '5': 9, '10': 'entryId'},
    {'1': 'session_id', '3': 2, '4': 1, '5': 9, '10': 'sessionId'},
    {
      '1': 'hand_id',
      '3': 3,
      '4': 1,
      '5': 9,
      '9': 0,
      '10': 'handId',
      '17': true
    },
    {'1': 'member_id', '3': 4, '4': 1, '5': 9, '10': 'memberId'},
    {'1': 'delta', '3': 5, '4': 1, '5': 18, '10': 'delta'},
    {'1': 'balance_after', '3': 6, '4': 1, '5': 4, '10': 'balanceAfter'},
    {'1': 'reason', '3': 7, '4': 1, '5': 9, '10': 'reason'},
    {
      '1': 'kind',
      '3': 8,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.ChipEntryKind',
      '10': 'kind'
    },
    {'1': 'event_cursor', '3': 9, '4': 1, '5': 4, '10': 'eventCursor'},
    {
      '1': 'actor_member_id',
      '3': 10,
      '4': 1,
      '5': 9,
      '9': 1,
      '10': 'actorMemberId',
      '17': true
    },
  ],
  '8': [
    {'1': '_hand_id'},
    {'1': '_actor_member_id'},
  ],
};

/// Descriptor for `ChipEntry`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List chipEntryDescriptor = $convert.base64Decode(
    'CglDaGlwRW50cnkSGQoIZW50cnlfaWQYASABKAlSB2VudHJ5SWQSHQoKc2Vzc2lvbl9pZBgCIA'
    'EoCVIJc2Vzc2lvbklkEhwKB2hhbmRfaWQYAyABKAlIAFIGaGFuZElkiAEBEhsKCW1lbWJlcl9p'
    'ZBgEIAEoCVIIbWVtYmVySWQSFAoFZGVsdGEYBSABKBJSBWRlbHRhEiMKDWJhbGFuY2VfYWZ0ZX'
    'IYBiABKARSDGJhbGFuY2VBZnRlchIWCgZyZWFzb24YByABKAlSBnJlYXNvbhIwCgRraW5kGAgg'
    'ASgOMhwuZGVra2kuY2FyZC52MS5DaGlwRW50cnlLaW5kUgRraW5kEiEKDGV2ZW50X2N1cnNvch'
    'gJIAEoBFILZXZlbnRDdXJzb3ISKwoPYWN0b3JfbWVtYmVyX2lkGAogASgJSAFSDWFjdG9yTWVt'
    'YmVySWSIAQFCCgoIX2hhbmRfaWRCEgoQX2FjdG9yX21lbWJlcl9pZA==');

@$core.Deprecated('Use listMySessionsRequestDescriptor instead')
const ListMySessionsRequest$json = {
  '1': 'ListMySessionsRequest',
  '2': [
    {'1': 'page_token', '3': 1, '4': 1, '5': 9, '10': 'pageToken'},
    {'1': 'page_size', '3': 2, '4': 1, '5': 13, '10': 'pageSize'},
  ],
};

/// Descriptor for `ListMySessionsRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listMySessionsRequestDescriptor = $convert.base64Decode(
    'ChVMaXN0TXlTZXNzaW9uc1JlcXVlc3QSHQoKcGFnZV90b2tlbhgBIAEoCVIJcGFnZVRva2VuEh'
    'sKCXBhZ2Vfc2l6ZRgCIAEoDVIIcGFnZVNpemU=');

@$core.Deprecated('Use listMySessionsResponseDescriptor instead')
const ListMySessionsResponse$json = {
  '1': 'ListMySessionsResponse',
  '2': [
    {
      '1': 'sessions',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.SessionSummary',
      '10': 'sessions'
    },
    {'1': 'next_page_token', '3': 2, '4': 1, '5': 9, '10': 'nextPageToken'},
  ],
};

/// Descriptor for `ListMySessionsResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listMySessionsResponseDescriptor = $convert.base64Decode(
    'ChZMaXN0TXlTZXNzaW9uc1Jlc3BvbnNlEjkKCHNlc3Npb25zGAEgAygLMh0uZGVra2kuY2FyZC'
    '52MS5TZXNzaW9uU3VtbWFyeVIIc2Vzc2lvbnMSJgoPbmV4dF9wYWdlX3Rva2VuGAIgASgJUg1u'
    'ZXh0UGFnZVRva2Vu');

@$core.Deprecated('Use sessionSummaryDescriptor instead')
const SessionSummary$json = {
  '1': 'SessionSummary',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'title', '3': 2, '4': 1, '5': 9, '10': 'title'},
    {
      '1': 'phase',
      '3': 3,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Phase',
      '10': 'phase'
    },
    {
      '1': 'updated_at_unix_ms',
      '3': 4,
      '4': 1,
      '5': 4,
      '10': 'updatedAtUnixMs'
    },
  ],
};

/// Descriptor for `SessionSummary`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List sessionSummaryDescriptor = $convert.base64Decode(
    'Cg5TZXNzaW9uU3VtbWFyeRIdCgpzZXNzaW9uX2lkGAEgASgJUglzZXNzaW9uSWQSFAoFdGl0bG'
    'UYAiABKAlSBXRpdGxlEioKBXBoYXNlGAMgASgOMhQuZGVra2kuY2FyZC52MS5QaGFzZVIFcGhh'
    'c2USKwoSdXBkYXRlZF9hdF91bml4X21zGAQgASgEUg91cGRhdGVkQXRVbml4TXM=');

@$core.Deprecated('Use listHandsRequestDescriptor instead')
const ListHandsRequest$json = {
  '1': 'ListHandsRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'page_token', '3': 2, '4': 1, '5': 9, '10': 'pageToken'},
    {'1': 'page_size', '3': 3, '4': 1, '5': 13, '10': 'pageSize'},
  ],
};

/// Descriptor for `ListHandsRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listHandsRequestDescriptor = $convert.base64Decode(
    'ChBMaXN0SGFuZHNSZXF1ZXN0Eh0KCnNlc3Npb25faWQYASABKAlSCXNlc3Npb25JZBIdCgpwYW'
    'dlX3Rva2VuGAIgASgJUglwYWdlVG9rZW4SGwoJcGFnZV9zaXplGAMgASgNUghwYWdlU2l6ZQ==');

@$core.Deprecated('Use listHandsResponseDescriptor instead')
const ListHandsResponse$json = {
  '1': 'ListHandsResponse',
  '2': [
    {
      '1': 'hands',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HandSummary',
      '10': 'hands'
    },
    {'1': 'next_page_token', '3': 2, '4': 1, '5': 9, '10': 'nextPageToken'},
  ],
};

/// Descriptor for `ListHandsResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listHandsResponseDescriptor = $convert.base64Decode(
    'ChFMaXN0SGFuZHNSZXNwb25zZRIwCgVoYW5kcxgBIAMoCzIaLmRla2tpLmNhcmQudjEuSGFuZF'
    'N1bW1hcnlSBWhhbmRzEiYKD25leHRfcGFnZV90b2tlbhgCIAEoCVINbmV4dFBhZ2VUb2tlbg==');

@$core.Deprecated('Use getHandRequestDescriptor instead')
const GetHandRequest$json = {
  '1': 'GetHandRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'hand_id', '3': 2, '4': 1, '5': 9, '10': 'handId'},
    {'1': 'page_token', '3': 3, '4': 1, '5': 9, '10': 'pageToken'},
    {'1': 'page_size', '3': 4, '4': 1, '5': 13, '10': 'pageSize'},
  ],
};

/// Descriptor for `GetHandRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getHandRequestDescriptor = $convert.base64Decode(
    'Cg5HZXRIYW5kUmVxdWVzdBIdCgpzZXNzaW9uX2lkGAEgASgJUglzZXNzaW9uSWQSFwoHaGFuZF'
    '9pZBgCIAEoCVIGaGFuZElkEh0KCnBhZ2VfdG9rZW4YAyABKAlSCXBhZ2VUb2tlbhIbCglwYWdl'
    'X3NpemUYBCABKA1SCHBhZ2VTaXpl');

@$core.Deprecated('Use getHandResponseDescriptor instead')
const GetHandResponse$json = {
  '1': 'GetHandResponse',
  '2': [
    {
      '1': 'hand',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HandSummary',
      '10': 'hand'
    },
    {
      '1': 'events',
      '3': 2,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.EventView',
      '10': 'events'
    },
    {'1': 'next_page_token', '3': 3, '4': 1, '5': 9, '10': 'nextPageToken'},
  ],
};

/// Descriptor for `GetHandResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getHandResponseDescriptor = $convert.base64Decode(
    'Cg9HZXRIYW5kUmVzcG9uc2USLgoEaGFuZBgBIAEoCzIaLmRla2tpLmNhcmQudjEuSGFuZFN1bW'
    '1hcnlSBGhhbmQSMAoGZXZlbnRzGAIgAygLMhguZGVra2kuY2FyZC52MS5FdmVudFZpZXdSBmV2'
    'ZW50cxImCg9uZXh0X3BhZ2VfdG9rZW4YAyABKAlSDW5leHRQYWdlVG9rZW4=');

@$core.Deprecated('Use listChipEntriesRequestDescriptor instead')
const ListChipEntriesRequest$json = {
  '1': 'ListChipEntriesRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'page_token', '3': 2, '4': 1, '5': 9, '10': 'pageToken'},
    {'1': 'page_size', '3': 3, '4': 1, '5': 13, '10': 'pageSize'},
  ],
};

/// Descriptor for `ListChipEntriesRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listChipEntriesRequestDescriptor = $convert.base64Decode(
    'ChZMaXN0Q2hpcEVudHJpZXNSZXF1ZXN0Eh0KCnNlc3Npb25faWQYASABKAlSCXNlc3Npb25JZB'
    'IdCgpwYWdlX3Rva2VuGAIgASgJUglwYWdlVG9rZW4SGwoJcGFnZV9zaXplGAMgASgNUghwYWdl'
    'U2l6ZQ==');

@$core.Deprecated('Use listChipEntriesResponseDescriptor instead')
const ListChipEntriesResponse$json = {
  '1': 'ListChipEntriesResponse',
  '2': [
    {
      '1': 'entries',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.ChipEntry',
      '10': 'entries'
    },
    {'1': 'next_page_token', '3': 2, '4': 1, '5': 9, '10': 'nextPageToken'},
  ],
};

/// Descriptor for `ListChipEntriesResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List listChipEntriesResponseDescriptor = $convert.base64Decode(
    'ChdMaXN0Q2hpcEVudHJpZXNSZXNwb25zZRIyCgdlbnRyaWVzGAEgAygLMhguZGVra2kuY2FyZC'
    '52MS5DaGlwRW50cnlSB2VudHJpZXMSJgoPbmV4dF9wYWdlX3Rva2VuGAIgASgJUg1uZXh0UGFn'
    'ZVRva2Vu');
