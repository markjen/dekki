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
    {
      '1': 'remove_member',
      '3': 18,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.RemoveMember',
      '9': 0,
      '10': 'removeMember'
    },
    {
      '1': 'end_hand',
      '3': 19,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'endHand'
    },
    {
      '1': 'reset_chips',
      '3': 20,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'resetChips'
    },
    {
      '1': 'move_deal',
      '3': 21,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.MoveDeal',
      '9': 0,
      '10': 'moveDeal'
    },
    {
      '1': 'set_euchre_config',
      '3': 22,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SetEuchreConfig',
      '9': 0,
      '10': 'setEuchreConfig'
    },
    {
      '1': 'set_big_two_config',
      '3': 23,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SetBigTwoConfig',
      '9': 0,
      '10': 'setBigTwoConfig'
    },
    {
      '1': 'set_turn_timer',
      '3': 24,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SetTurnTimer',
      '9': 0,
      '10': 'setTurnTimer'
    },
    {
      '1': 'add_computer_seat',
      '3': 25,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.ComputerSeatChange',
      '9': 0,
      '10': 'addComputerSeat'
    },
    {
      '1': 'remove_computer_seat',
      '3': 26,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.ComputerSeatChange',
      '9': 0,
      '10': 'removeComputerSeat'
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
    'dFN0YWNrSABSD2J1bGtBZGp1c3RTdGFjaxJCCg1yZW1vdmVfbWVtYmVyGBIgASgLMhsuZGVra2'
    'kuY2FyZC52MS5SZW1vdmVNZW1iZXJIAFIMcmVtb3ZlTWVtYmVyEjEKCGVuZF9oYW5kGBMgASgL'
    'MhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUgdlbmRIYW5kEjcKC3Jlc2V0X2NoaXBzGBQgASgLMh'
    'QuZGVra2kuY2FyZC52MS5FbXB0eUgAUgpyZXNldENoaXBzEjYKCW1vdmVfZGVhbBgVIAEoCzIX'
    'LmRla2tpLmNhcmQudjEuTW92ZURlYWxIAFIIbW92ZURlYWwSTAoRc2V0X2V1Y2hyZV9jb25maW'
    'cYFiABKAsyHi5kZWtraS5jYXJkLnYxLlNldEV1Y2hyZUNvbmZpZ0gAUg9zZXRFdWNocmVDb25m'
    'aWcSTQoSc2V0X2JpZ190d29fY29uZmlnGBcgASgLMh4uZGVra2kuY2FyZC52MS5TZXRCaWdUd2'
    '9Db25maWdIAFIPc2V0QmlnVHdvQ29uZmlnEkMKDnNldF90dXJuX3RpbWVyGBggASgLMhsuZGVr'
    'a2kuY2FyZC52MS5TZXRUdXJuVGltZXJIAFIMc2V0VHVyblRpbWVyEk8KEWFkZF9jb21wdXRlcl'
    '9zZWF0GBkgASgLMiEuZGVra2kuY2FyZC52MS5Db21wdXRlclNlYXRDaGFuZ2VIAFIPYWRkQ29t'
    'cHV0ZXJTZWF0ElUKFHJlbW92ZV9jb21wdXRlcl9zZWF0GBogASgLMiEuZGVra2kuY2FyZC52MS'
    '5Db21wdXRlclNlYXRDaGFuZ2VIAFIScmVtb3ZlQ29tcHV0ZXJTZWF0QgkKB2NvbW1hbmQ=');

@$core.Deprecated('Use computerSeatChangeDescriptor instead')
const ComputerSeatChange$json = {
  '1': 'ComputerSeatChange',
  '2': [
    {'1': 'seat_number', '3': 1, '4': 1, '5': 13, '10': 'seatNumber'},
  ],
};

/// Descriptor for `ComputerSeatChange`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List computerSeatChangeDescriptor = $convert.base64Decode(
    'ChJDb21wdXRlclNlYXRDaGFuZ2USHwoLc2VhdF9udW1iZXIYASABKA1SCnNlYXROdW1iZXI=');

@$core.Deprecated('Use setTurnTimerDescriptor instead')
const SetTurnTimer$json = {
  '1': 'SetTurnTimer',
  '2': [
    {
      '1': 'seconds',
      '3': 1,
      '4': 1,
      '5': 13,
      '9': 0,
      '10': 'seconds',
      '17': true
    },
  ],
  '8': [
    {'1': '_seconds'},
  ],
};

/// Descriptor for `SetTurnTimer`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List setTurnTimerDescriptor = $convert.base64Decode(
    'CgxTZXRUdXJuVGltZXISHQoHc2Vjb25kcxgBIAEoDUgAUgdzZWNvbmRziAEBQgoKCF9zZWNvbm'
    'Rz');

@$core.Deprecated('Use setEuchreConfigDescriptor instead')
const SetEuchreConfig$json = {
  '1': 'SetEuchreConfig',
  '2': [
    {'1': 'stick_the_dealer', '3': 1, '4': 1, '5': 8, '10': 'stickTheDealer'},
    {
      '1': 'allow_defend_alone',
      '3': 2,
      '4': 1,
      '5': 8,
      '10': 'allowDefendAlone'
    },
  ],
};

/// Descriptor for `SetEuchreConfig`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List setEuchreConfigDescriptor = $convert.base64Decode(
    'Cg9TZXRFdWNocmVDb25maWcSKAoQc3RpY2tfdGhlX2RlYWxlchgBIAEoCFIOc3RpY2tUaGVEZW'
    'FsZXISLAoSYWxsb3dfZGVmZW5kX2Fsb25lGAIgASgIUhBhbGxvd0RlZmVuZEFsb25l');

@$core.Deprecated('Use setBigTwoConfigDescriptor instead')
const SetBigTwoConfig$json = {
  '1': 'SetBigTwoConfig',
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

/// Descriptor for `SetBigTwoConfig`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List setBigTwoConfigDescriptor = $convert.base64Decode(
    'Cg9TZXRCaWdUd29Db25maWcSOQoZdGhyZWVfZGlhbW9uZHNfZXZlcnlfaGFuZBgBIAEoCFIWdG'
    'hyZWVEaWFtb25kc0V2ZXJ5SGFuZBIpChFzdG9wX29uX2ZpcnN0X291dBgCIAEoCFIOc3RvcE9u'
    'Rmlyc3RPdXQ=');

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

@$core.Deprecated('Use removeMemberDescriptor instead')
const RemoveMember$json = {
  '1': 'RemoveMember',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
  ],
};

/// Descriptor for `RemoveMember`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List removeMemberDescriptor = $convert.base64Decode(
    'CgxSZW1vdmVNZW1iZXISGwoJbWVtYmVyX2lkGAEgASgJUghtZW1iZXJJZA==');

@$core.Deprecated('Use moveDealDescriptor instead')
const MoveDeal$json = {
  '1': 'MoveDeal',
  '2': [
    {'1': 'seat_number', '3': 1, '4': 1, '5': 13, '10': 'seatNumber'},
  ],
};

/// Descriptor for `MoveDeal`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List moveDealDescriptor = $convert.base64Decode(
    'CghNb3ZlRGVhbBIfCgtzZWF0X251bWJlchgBIAEoDVIKc2VhdE51bWJlcg==');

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
  '9': [
    {'1': 2, '2': 12},
  ],
  '10': [
    'play_cards',
    'pass_cards',
    'pass_turn',
    'choose_trump',
    'discard',
    'check',
    'call',
    'wager_to',
    'fold',
    'all_in'
  ],
};

/// Descriptor for `TurnCommand`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List turnCommandDescriptor = $convert.base64Decode(
    'CgtUdXJuQ29tbWFuZBIXCgdoYW5kX2lkGAEgASgJUgZoYW5kSWQSNgoGaGVhcnRzGAwgASgLMh'
    'wuZGVra2kuY2FyZC52MS5IZWFydHNDb21tYW5kSABSBmhlYXJ0cxI3Cgdob2xkX2VtGA0gASgL'
    'MhwuZGVra2kuY2FyZC52MS5Ib2xkRW1Db21tYW5kSABSBmhvbGRFbRI3CgdiaWdfdHdvGA4gAS'
    'gLMhwuZGVra2kuY2FyZC52MS5CaWdUd29Db21tYW5kSABSBmJpZ1R3bxI2CgZldWNocmUYDyAB'
    'KAsyHC5kZWtraS5jYXJkLnYxLkV1Y2hyZUNvbW1hbmRIAFIGZXVjaHJlQggKBmFjdGlvbkoECA'
    'IQDFIKcGxheV9jYXJkc1IKcGFzc19jYXJkc1IJcGFzc190dXJuUgxjaG9vc2VfdHJ1bXBSB2Rp'
    'c2NhcmRSBWNoZWNrUgRjYWxsUgh3YWdlcl90b1IEZm9sZFIGYWxsX2lu');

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
