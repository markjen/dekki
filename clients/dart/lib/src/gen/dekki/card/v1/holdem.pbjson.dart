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

@$core.Deprecated('Use holdEmPhaseDescriptor instead')
const HoldEmPhase$json = {
  '1': 'HoldEmPhase',
  '2': [
    {'1': 'HOLD_EM_PHASE_UNSPECIFIED', '2': 0},
    {'1': 'HOLD_EM_PHASE_PREFLOP', '2': 1},
    {'1': 'HOLD_EM_PHASE_FLOP', '2': 2},
    {'1': 'HOLD_EM_PHASE_TURN', '2': 3},
    {'1': 'HOLD_EM_PHASE_RIVER', '2': 4},
    {'1': 'HOLD_EM_PHASE_SHOWDOWN', '2': 5},
    {'1': 'HOLD_EM_PHASE_COMPLETE', '2': 6},
  ],
};

/// Descriptor for `HoldEmPhase`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List holdEmPhaseDescriptor = $convert.base64Decode(
    'CgtIb2xkRW1QaGFzZRIdChlIT0xEX0VNX1BIQVNFX1VOU1BFQ0lGSUVEEAASGQoVSE9MRF9FTV'
    '9QSEFTRV9QUkVGTE9QEAESFgoSSE9MRF9FTV9QSEFTRV9GTE9QEAISFgoSSE9MRF9FTV9QSEFT'
    'RV9UVVJOEAMSFwoTSE9MRF9FTV9QSEFTRV9SSVZFUhAEEhoKFkhPTERfRU1fUEhBU0VfU0hPV0'
    'RPV04QBRIaChZIT0xEX0VNX1BIQVNFX0NPTVBMRVRFEAY=');

@$core.Deprecated('Use holdEmRulesDescriptor instead')
const HoldEmRules$json = {
  '1': 'HoldEmRules',
  '2': [
    {'1': 'small_blind', '3': 1, '4': 1, '5': 4, '10': 'smallBlind'},
    {'1': 'big_blind', '3': 2, '4': 1, '5': 4, '10': 'bigBlind'},
    {'1': 'starting_stack', '3': 3, '4': 1, '5': 4, '10': 'startingStack'},
    {'1': 'max_seats', '3': 4, '4': 1, '5': 13, '10': 'maxSeats'},
  ],
};

/// Descriptor for `HoldEmRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmRulesDescriptor = $convert.base64Decode(
    'CgtIb2xkRW1SdWxlcxIfCgtzbWFsbF9ibGluZBgBIAEoBFIKc21hbGxCbGluZBIbCgliaWdfYm'
    'xpbmQYAiABKARSCGJpZ0JsaW5kEiUKDnN0YXJ0aW5nX3N0YWNrGAMgASgEUg1zdGFydGluZ1N0'
    'YWNrEhsKCW1heF9zZWF0cxgEIAEoDVIIbWF4U2VhdHM=');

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
    {'1': 'winner_member_ids', '3': 3, '4': 3, '5': 9, '10': 'winnerMemberIds'},
    {'1': 'is_refund', '3': 4, '4': 1, '5': 8, '10': 'isRefund'},
  ],
};

/// Descriptor for `Pot`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List potDescriptor = $convert.base64Decode(
    'CgNQb3QSFgoGYW1vdW50GAEgASgEUgZhbW91bnQSLgoTZWxpZ2libGVfbWVtYmVyX2lkcxgCIA'
    'MoCVIRZWxpZ2libGVNZW1iZXJJZHMSKgoRd2lubmVyX21lbWJlcl9pZHMYAyADKAlSD3dpbm5l'
    'ck1lbWJlcklkcxIbCglpc19yZWZ1bmQYBCABKAhSCGlzUmVmdW5k');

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

@$core.Deprecated('Use holdEmLegalActionDescriptor instead')
const HoldEmLegalAction$json = {
  '1': 'HoldEmLegalAction',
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
      '6': '.dekki.card.v1.CallOption',
      '9': 0,
      '10': 'call'
    },
    {
      '1': 'wager',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.WagerOption',
      '9': 0,
      '10': 'wager'
    },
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
      '6': '.dekki.card.v1.AllInOption',
      '9': 0,
      '10': 'allIn'
    },
  ],
  '8': [
    {'1': 'action'},
  ],
};

/// Descriptor for `HoldEmLegalAction`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmLegalActionDescriptor = $convert.base64Decode(
    'ChFIb2xkRW1MZWdhbEFjdGlvbhIsCgVjaGVjaxgBIAEoCzIULmRla2tpLmNhcmQudjEuRW1wdH'
    'lIAFIFY2hlY2sSLwoEY2FsbBgCIAEoCzIZLmRla2tpLmNhcmQudjEuQ2FsbE9wdGlvbkgAUgRj'
    'YWxsEjIKBXdhZ2VyGAMgASgLMhouZGVra2kuY2FyZC52MS5XYWdlck9wdGlvbkgAUgV3YWdlch'
    'IqCgRmb2xkGAQgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eUgAUgRmb2xkEjMKBmFsbF9pbhgF'
    'IAEoCzIaLmRla2tpLmNhcmQudjEuQWxsSW5PcHRpb25IAFIFYWxsSW5CCAoGYWN0aW9u');

@$core.Deprecated('Use holdEmRevealDescriptor instead')
const HoldEmReveal$json = {
  '1': 'HoldEmReveal',
  '2': [
    {'1': 'seat', '3': 1, '4': 1, '5': 13, '10': 'seat'},
    {
      '1': 'hole_cards',
      '3': 2,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'holeCards'
    },
    {'1': 'hand_name', '3': 3, '4': 1, '5': 9, '10': 'handName'},
    {'1': 'shown', '3': 4, '4': 1, '5': 8, '10': 'shown'},
  ],
};

/// Descriptor for `HoldEmReveal`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmRevealDescriptor = $convert.base64Decode(
    'CgxIb2xkRW1SZXZlYWwSEgoEc2VhdBgBIAEoDVIEc2VhdBIyCgpob2xlX2NhcmRzGAIgAygLMh'
    'MuZGVra2kuY2FyZC52MS5DYXJkUglob2xlQ2FyZHMSGwoJaGFuZF9uYW1lGAMgASgJUghoYW5k'
    'TmFtZRIUCgVzaG93bhgEIAEoCFIFc2hvd24=');

@$core.Deprecated('Use holdEmAwardDescriptor instead')
const HoldEmAward$json = {
  '1': 'HoldEmAward',
  '2': [
    {'1': 'seat', '3': 1, '4': 1, '5': 13, '10': 'seat'},
    {'1': 'amount', '3': 2, '4': 1, '5': 4, '10': 'amount'},
  ],
};

/// Descriptor for `HoldEmAward`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmAwardDescriptor = $convert.base64Decode(
    'CgtIb2xkRW1Bd2FyZBISCgRzZWF0GAEgASgNUgRzZWF0EhYKBmFtb3VudBgCIAEoBFIGYW1vdW'
    '50');

@$core.Deprecated('Use holdEmViewDescriptor instead')
const HoldEmView$json = {
  '1': 'HoldEmView',
  '2': [
    {
      '1': 'phase',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.HoldEmPhase',
      '10': 'phase'
    },
    {'1': 'button_seat', '3': 2, '4': 1, '5': 13, '10': 'buttonSeat'},
    {'1': 'small_blind_seat', '3': 3, '4': 1, '5': 13, '10': 'smallBlindSeat'},
    {'1': 'big_blind_seat', '3': 4, '4': 1, '5': 13, '10': 'bigBlindSeat'},
    {'1': 'turn_seat', '3': 5, '4': 1, '5': 13, '10': 'turnSeat'},
    {'1': 'current_bet', '3': 6, '4': 1, '5': 4, '10': 'currentBet'},
    {'1': 'last_full_raise', '3': 7, '4': 1, '5': 4, '10': 'lastFullRaise'},
    {'1': 'small_blind', '3': 8, '4': 1, '5': 4, '10': 'smallBlind'},
    {'1': 'big_blind', '3': 9, '4': 1, '5': 4, '10': 'bigBlind'},
    {
      '1': 'board',
      '3': 10,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'board'
    },
    {
      '1': 'own_cards',
      '3': 11,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'ownCards'
    },
    {
      '1': 'pots',
      '3': 12,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Pot',
      '10': 'pots'
    },
    {
      '1': 'legal_actions',
      '3': 13,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HoldEmLegalAction',
      '10': 'legalActions'
    },
    {
      '1': 'street_commitments',
      '3': 14,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.MemberAmount',
      '10': 'streetCommitments'
    },
    {
      '1': 'reveals',
      '3': 15,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HoldEmReveal',
      '10': 'reveals'
    },
    {
      '1': 'awards',
      '3': 16,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.HoldEmAward',
      '10': 'awards'
    },
    {'1': 'fold_win_seat', '3': 17, '4': 1, '5': 13, '10': 'foldWinSeat'},
  ],
};

/// Descriptor for `HoldEmView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List holdEmViewDescriptor = $convert.base64Decode(
    'CgpIb2xkRW1WaWV3EjAKBXBoYXNlGAEgASgOMhouZGVra2kuY2FyZC52MS5Ib2xkRW1QaGFzZV'
    'IFcGhhc2USHwoLYnV0dG9uX3NlYXQYAiABKA1SCmJ1dHRvblNlYXQSKAoQc21hbGxfYmxpbmRf'
    'c2VhdBgDIAEoDVIOc21hbGxCbGluZFNlYXQSJAoOYmlnX2JsaW5kX3NlYXQYBCABKA1SDGJpZ0'
    'JsaW5kU2VhdBIbCgl0dXJuX3NlYXQYBSABKA1SCHR1cm5TZWF0Eh8KC2N1cnJlbnRfYmV0GAYg'
    'ASgEUgpjdXJyZW50QmV0EiYKD2xhc3RfZnVsbF9yYWlzZRgHIAEoBFINbGFzdEZ1bGxSYWlzZR'
    'IfCgtzbWFsbF9ibGluZBgIIAEoBFIKc21hbGxCbGluZBIbCgliaWdfYmxpbmQYCSABKARSCGJp'
    'Z0JsaW5kEikKBWJvYXJkGAogAygLMhMuZGVra2kuY2FyZC52MS5DYXJkUgVib2FyZBIwCglvd2'
    '5fY2FyZHMYCyADKAsyEy5kZWtraS5jYXJkLnYxLkNhcmRSCG93bkNhcmRzEiYKBHBvdHMYDCAD'
    'KAsyEi5kZWtraS5jYXJkLnYxLlBvdFIEcG90cxJFCg1sZWdhbF9hY3Rpb25zGA0gAygLMiAuZG'
    'Vra2kuY2FyZC52MS5Ib2xkRW1MZWdhbEFjdGlvblIMbGVnYWxBY3Rpb25zEkoKEnN0cmVldF9j'
    'b21taXRtZW50cxgOIAMoCzIbLmRla2tpLmNhcmQudjEuTWVtYmVyQW1vdW50UhFzdHJlZXRDb2'
    '1taXRtZW50cxI1CgdyZXZlYWxzGA8gAygLMhsuZGVra2kuY2FyZC52MS5Ib2xkRW1SZXZlYWxS'
    'B3JldmVhbHMSMgoGYXdhcmRzGBAgAygLMhouZGVra2kuY2FyZC52MS5Ib2xkRW1Bd2FyZFIGYX'
    'dhcmRzEiIKDWZvbGRfd2luX3NlYXQYESABKA1SC2ZvbGRXaW5TZWF0');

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
