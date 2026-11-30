//
//  Generated code. Do not modify.
//  source: dekki/card/v1/commands.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use adjustKindDescriptor instead')
const AdjustKind$json = {
  '1': 'AdjustKind',
  '2': [
    {'1': 'ADJUST_KIND_UNSPECIFIED', '2': 0},
    {'1': 'ADJUST_KIND_GRANT', '2': 1},
    {'1': 'ADJUST_KIND_CORRECTION', '2': 2},
    {'1': 'ADJUST_KIND_REMOVAL', '2': 3},
  ],
};

/// Descriptor for `AdjustKind`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List adjustKindDescriptor = $convert.base64Decode(
    'CgpBZGp1c3RLaW5kEhsKF0FESlVTVF9LSU5EX1VOU1BFQ0lGSUVEEAASFQoRQURKVVNUX0tJTk'
    'RfR1JBTlQQARIaChZBREpVU1RfS0lORF9DT1JSRUNUSU9OEAISFwoTQURKVVNUX0tJTkRfUkVN'
    'T1ZBTBAD');

@$core.Deprecated('Use applyCommandRequestDescriptor instead')
const ApplyCommandRequest$json = {
  '1': 'ApplyCommandRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'request_id', '3': 2, '4': 1, '5': 9, '10': 'requestId'},
    {
      '1': 'expected_state_version',
      '3': 3,
      '4': 1,
      '5': 4,
      '10': 'expectedStateVersion'
    },
    {'1': 'authority_epoch', '3': 4, '4': 1, '5': 4, '10': 'authorityEpoch'},
    {
      '1': 'expected_turn_token',
      '3': 16,
      '4': 1,
      '5': 4,
      '10': 'expectedTurnToken'
    },
    {
      '1': 'select_game',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '9': 0,
      '10': 'selectGame'
    },
    {
      '1': 'set_seat',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SeatChange',
      '9': 0,
      '10': 'setSeat'
    },
    {
      '1': 'set_ready',
      '3': 7,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SetReady',
      '9': 0,
      '10': 'setReady'
    },
    {
      '1': 'start_hand',
      '3': 8,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'startHand'
    },
    {
      '1': 'adjust_stack',
      '3': 9,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.AdjustStack',
      '9': 0,
      '10': 'adjustStack'
    },
    {
      '1': 'act',
      '3': 10,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.TurnCommand',
      '9': 0,
      '10': 'act'
    },
    {
      '1': 'rotate_invite',
      '3': 11,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'rotateInvite'
    },
    {
      '1': 'archive',
      '3': 12,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'archive'
    },
    {
      '1': 'set_default_stack',
      '3': 13,
      '4': 1,
      '5': 4,
      '9': 0,
      '10': 'setDefaultStack'
    },
    {
      '1': 'restore',
      '3': 14,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'restore'
    },
    {
      '1': 'leave_session',
      '3': 15,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'leaveSession'
    },
    {
      '1': 'bulk_adjust_stack',
      '3': 17,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.BulkAdjustStack',
      '9': 0,
      '10': 'bulkAdjustStack'
    },
  ],
  '8': [
    {'1': 'command'},
  ],
};

/// Descriptor for `ApplyCommandRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List applyCommandRequestDescriptor = $convert.base64Decode(
    'ChNBcHBseUNvbW1hbmRSZXF1ZXN0Eh0KCnNlc3Npb25faWQYASABKAlSCXNlc3Npb25JZBIdCg'
    'pyZXF1ZXN0X2lkGAIgASgJUglyZXF1ZXN0SWQSNAoWZXhwZWN0ZWRfc3RhdGVfdmVyc2lvbhgD'
    'IAEoBFIUZXhwZWN0ZWRTdGF0ZVZlcnNpb24SJwoPYXV0aG9yaXR5X2Vwb2NoGAQgASgEUg5hdX'
    'Rob3JpdHlFcG9jaBIuChNleHBlY3RlZF90dXJuX3Rva2VuGBAgASgEUhFleHBlY3RlZFR1cm5U'
    'b2tlbhI7CgtzZWxlY3RfZ2FtZRgFIAEoCzIYLmRla2tpLmNhcmQudjEuR2FtZVJ1bGVzSABSCn'
    'NlbGVjdEdhbWUSNgoIc2V0X3NlYXQYBiABKAsyGS5kZWtraS5jYXJkLnYxLlNlYXRDaGFuZ2VI'
    'AFIHc2V0U2VhdBI2CglzZXRfcmVhZHkYByABKAsyFy5kZWtraS5jYXJkLnYxLlNldFJlYWR5SA'
    'BSCHNldFJlYWR5EjUKCnN0YXJ0X2hhbmQYCCABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABS'
    'CXN0YXJ0SGFuZBI/CgxhZGp1c3Rfc3RhY2sYCSABKAsyGi5kZWtraS5jYXJkLnYxLkFkanVzdF'
    'N0YWNrSABSC2FkanVzdFN0YWNrEi4KA2FjdBgKIAEoCzIaLmRla2tpLmNhcmQudjEuVHVybkNv'
    'bW1hbmRIAFIDYWN0EjsKDXJvdGF0ZV9pbnZpdGUYCyABKAsyFC5kZWtraS5jYXJkLnYxLkVtcH'
    'R5SABSDHJvdGF0ZUludml0ZRIwCgdhcmNoaXZlGAwgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0'
    'eUgAUgdhcmNoaXZlEiwKEXNldF9kZWZhdWx0X3N0YWNrGA0gASgESABSD3NldERlZmF1bHRTdG'
    'FjaxIwCgdyZXN0b3JlGA4gASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUgdyZXN0b3JlEjsK'
    'DWxlYXZlX3Nlc3Npb24YDyABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSDGxlYXZlU2Vzc2'
    'lvbhJMChFidWxrX2FkanVzdF9zdGFjaxgRIAEoCzIeLmRla2tpLmNhcmQudjEuQnVsa0FkanVz'
    'dFN0YWNrSABSD2J1bGtBZGp1c3RTdGFja0IJCgdjb21tYW5k');

@$core.Deprecated('Use seatChangeDescriptor instead')
const SeatChange$json = {
  '1': 'SeatChange',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {
      '1': 'seat_number',
      '3': 2,
      '4': 1,
      '5': 13,
      '9': 0,
      '10': 'seatNumber',
      '17': true
    },
  ],
  '8': [
    {'1': '_seat_number'},
  ],
};

/// Descriptor for `SeatChange`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List seatChangeDescriptor = $convert.base64Decode(
    'CgpTZWF0Q2hhbmdlEhsKCW1lbWJlcl9pZBgBIAEoCVIIbWVtYmVySWQSJAoLc2VhdF9udW1iZX'
    'IYAiABKA1IAFIKc2VhdE51bWJlcogBAUIOCgxfc2VhdF9udW1iZXI=');

@$core.Deprecated('Use setReadyDescriptor instead')
const SetReady$json = {
  '1': 'SetReady',
  '2': [
    {'1': 'ready', '3': 1, '4': 1, '5': 8, '10': 'ready'},
  ],
};

/// Descriptor for `SetReady`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List setReadyDescriptor =
    $convert.base64Decode('CghTZXRSZWFkeRIUCgVyZWFkeRgBIAEoCFIFcmVhZHk=');

@$core.Deprecated('Use adjustStackDescriptor instead')
const AdjustStack$json = {
  '1': 'AdjustStack',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {'1': 'delta', '3': 2, '4': 1, '5': 18, '10': 'delta'},
    {'1': 'reason', '3': 3, '4': 1, '5': 9, '10': 'reason'},
    {
      '1': 'kind',
      '3': 4,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.AdjustKind',
      '10': 'kind'
    },
  ],
};

/// Descriptor for `AdjustStack`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List adjustStackDescriptor = $convert.base64Decode(
    'CgtBZGp1c3RTdGFjaxIbCgltZW1iZXJfaWQYASABKAlSCG1lbWJlcklkEhQKBWRlbHRhGAIgAS'
    'gSUgVkZWx0YRIWCgZyZWFzb24YAyABKAlSBnJlYXNvbhItCgRraW5kGAQgASgOMhkuZGVra2ku'
    'Y2FyZC52MS5BZGp1c3RLaW5kUgRraW5k');

@$core.Deprecated('Use bulkAdjustStackDescriptor instead')
const BulkAdjustStack$json = {
  '1': 'BulkAdjustStack',
  '2': [
    {
      '1': 'adjustments',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.AdjustStack',
      '10': 'adjustments'
    },
  ],
};

/// Descriptor for `BulkAdjustStack`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List bulkAdjustStackDescriptor = $convert.base64Decode(
    'Cg9CdWxrQWRqdXN0U3RhY2sSPAoLYWRqdXN0bWVudHMYASADKAsyGi5kZWtraS5jYXJkLnYxLk'
    'FkanVzdFN0YWNrUgthZGp1c3RtZW50cw==');

@$core.Deprecated('Use turnCommandDescriptor instead')
const TurnCommand$json = {
  '1': 'TurnCommand',
  '2': [
    {'1': 'hand_id', '3': 1, '4': 1, '5': 9, '10': 'handId'},
    {
      '1': 'play_cards',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '9': 0,
      '10': 'playCards'
    },
    {
      '1': 'pass_cards',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardList',
      '9': 0,
      '10': 'passCards'
    },
    {
      '1': 'pass_turn',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'passTurn'
    },
    {
      '1': 'choose_trump',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.TrumpChoice',
      '9': 0,
      '10': 'chooseTrump'
    },
    {
      '1': 'discard',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '9': 0,
      '10': 'discard'
    },
    {
      '1': 'check',
      '3': 7,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'check'
    },
    {
      '1': 'call',
      '3': 8,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'call'
    },
    {'1': 'wager_to', '3': 9, '4': 1, '5': 4, '9': 0, '10': 'wagerTo'},
    {
      '1': 'fold',
      '3': 10,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'fold'
    },
    {
      '1': 'all_in',
      '3': 11,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'allIn'
    },
    {
      '1': 'hearts',
      '3': 12,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HeartsCommand',
      '9': 0,
      '10': 'hearts'
    },
    {
      '1': 'hold_em',
      '3': 13,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HoldEmCommand',
      '9': 0,
      '10': 'holdEm'
    },
    {
      '1': 'big_two',
      '3': 14,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.BigTwoCommand',
      '9': 0,
      '10': 'bigTwo'
    },
    {
      '1': 'euchre',
      '3': 15,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.EuchreCommand',
      '9': 0,
      '10': 'euchre'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `TurnCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List turnCommandDescriptor = $convert.base64Decode(
    'CgtUdXJuQ29tbWFuZBIXCgdoYW5kX2lkGAEgASgJUgZoYW5kSWQSOAoKcGxheV9jYXJkcxgCIA'
    'EoCzIXLmRla2tpLmNhcmQudjEuQ2FyZExpc3RIAFIJcGxheUNhcmRzEjgKCnBhc3NfY2FyZHMY'
    'AyABKAsyFy5kZWtraS5jYXJkLnYxLkNhcmRMaXN0SABSCXBhc3NDYXJkcxIzCglwYXNzX3R1cm'
    '4YBCABKAsyFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSCHBhc3NUdXJuEj8KDGNob29zZV90cnVt'
    'cBgFIAEoCzIaLmRla2tpLmNhcmQudjEuVHJ1bXBDaG9pY2VIAFILY2hvb3NlVHJ1bXASLwoHZG'
    'lzY2FyZBgGIAEoCzITLmRla2tpLmNhcmQudjEuQ2FyZEgAUgdkaXNjYXJkEiwKBWNoZWNrGAcg'
    'ASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUgVjaGVjaxIqCgRjYWxsGAggASgLMhQuZGVra2'
    'kuY2FyZC52MS5FbXB0eUgAUgRjYWxsEhsKCHdhZ2VyX3RvGAkgASgESABSB3dhZ2VyVG8SKgoE'
    'Zm9sZBgKIAEoCzIULmRla2tpLmNhcmQudjEuRW1wdHlIAFIEZm9sZBItCgZhbGxfaW4YCyABKA'
    'syFC5kZWtraS5jYXJkLnYxLkVtcHR5SABSBWFsbEluEjYKBmhlYXJ0cxgMIAEoCzIcLmRla2tp'
    'LmNhcmQudjEuSGVhcnRzQ29tbWFuZEgAUgZoZWFydHMSNwoHaG9sZF9lbRgNIAEoCzIcLmRla2'
    'tpLmNhcmQudjEuSG9sZEVtQ29tbWFuZEgAUgZob2xkRW0SNwoHYmlnX3R3bxgOIAEoCzIcLmRl'
    'a2tpLmNhcmQudjEuQmlnVHdvQ29tbWFuZEgAUgZiaWdUd28SNgoGZXVjaHJlGA8gASgLMhwuZG'
    'Vra2kuY2FyZC52MS5FdWNocmVDb21tYW5kSABSBmV1Y2hyZUIICgZhY3Rpb24=');

@$core.Deprecated('Use applyCommandResponseDescriptor instead')
const ApplyCommandResponse$json = {
  '1': 'ApplyCommandResponse',
  '2': [
    {
      '1': 'committed_state_version',
      '3': 1,
      '4': 1,
      '5': 4,
      '10': 'committedStateVersion'
    },
    {
      '1': 'committed_event_cursor',
      '3': 2,
      '4': 1,
      '5': 4,
      '10': 'committedEventCursor'
    },
    {
      '1': 'session',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'session'
    },
  ],
};

/// Descriptor for `ApplyCommandResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List applyCommandResponseDescriptor = $convert.base64Decode(
    'ChRBcHBseUNvbW1hbmRSZXNwb25zZRI2Chdjb21taXR0ZWRfc3RhdGVfdmVyc2lvbhgBIAEoBF'
    'IVY29tbWl0dGVkU3RhdGVWZXJzaW9uEjQKFmNvbW1pdHRlZF9ldmVudF9jdXJzb3IYAiABKARS'
    'FGNvbW1pdHRlZEV2ZW50Q3Vyc29yEjQKB3Nlc3Npb24YAyABKAsyGi5kZWtraS5jYXJkLnYxLl'
    'Nlc3Npb25WaWV3UgdzZXNzaW9u');
