//
//  Generated code. Do not modify.
//  source: dekki/card/v1/table.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use reportReasonDescriptor instead')
const ReportReason$json = {
  '1': 'ReportReason',
  '2': [
    {'1': 'REPORT_REASON_UNSPECIFIED', '2': 0},
    {'1': 'REPORT_REASON_OFFENSIVE_NAME', '2': 1},
    {'1': 'REPORT_REASON_IMPERSONATION', '2': 2},
    {'1': 'REPORT_REASON_SPAM', '2': 3},
    {'1': 'REPORT_REASON_OTHER', '2': 4},
  ],
};

/// Descriptor for `ReportReason`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List reportReasonDescriptor = $convert.base64Decode(
    'CgxSZXBvcnRSZWFzb24SHQoZUkVQT1JUX1JFQVNPTl9VTlNQRUNJRklFRBAAEiAKHFJFUE9SVF'
    '9SRUFTT05fT0ZGRU5TSVZFX05BTUUQARIfChtSRVBPUlRfUkVBU09OX0lNUEVSU09OQVRJT04Q'
    'AhIWChJSRVBPUlRfUkVBU09OX1NQQU0QAxIXChNSRVBPUlRfUkVBU09OX09USEVSEAQ=');

@$core.Deprecated('Use gameRulesDescriptor instead')
const GameRules$json = {
  '1': 'GameRules',
  '2': [
    {
      '1': 'game',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Game',
      '10': 'game'
    },
    {'1': 'rules_version', '3': 2, '4': 1, '5': 9, '10': 'rulesVersion'},
    {
      '1': 'hold_em',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HoldEmRules',
      '9': 0,
      '10': 'holdEm'
    },
    {
      '1': 'hearts',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HeartsRules',
      '9': 0,
      '10': 'hearts'
    },
    {
      '1': 'big_two',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.BigTwoRules',
      '9': 0,
      '10': 'bigTwo'
    },
    {
      '1': 'euchre',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.EuchreRules',
      '9': 0,
      '10': 'euchre'
    },
  ],
  '8': [
    {'1': 'settings'},
  ],
};

/// Descriptor for `GameRules`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List gameRulesDescriptor = $convert.base64Decode(
    'CglHYW1lUnVsZXMSJwoEZ2FtZRgBIAEoDjITLmRla2tpLmNhcmQudjEuR2FtZVIEZ2FtZRIjCg'
    '1ydWxlc192ZXJzaW9uGAIgASgJUgxydWxlc1ZlcnNpb24SNQoHaG9sZF9lbRgDIAEoCzIaLmRl'
    'a2tpLmNhcmQudjEuSG9sZEVtUnVsZXNIAFIGaG9sZEVtEjQKBmhlYXJ0cxgEIAEoCzIaLmRla2'
    'tpLmNhcmQudjEuSGVhcnRzUnVsZXNIAFIGaGVhcnRzEjUKB2JpZ190d28YBSABKAsyGi5kZWtr'
    'aS5jYXJkLnYxLkJpZ1R3b1J1bGVzSABSBmJpZ1R3bxI0CgZldWNocmUYBiABKAsyGi5kZWtraS'
    '5jYXJkLnYxLkV1Y2hyZVJ1bGVzSABSBmV1Y2hyZUIKCghzZXR0aW5ncw==');

@$core.Deprecated('Use createSessionRequestDescriptor instead')
const CreateSessionRequest$json = {
  '1': 'CreateSessionRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'title', '3': 2, '4': 1, '5': 9, '10': 'title'},
    {'1': 'display_name', '3': 3, '4': 1, '5': 9, '10': 'displayName'},
  ],
};

/// Descriptor for `CreateSessionRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List createSessionRequestDescriptor = $convert.base64Decode(
    'ChRDcmVhdGVTZXNzaW9uUmVxdWVzdBIdCgpyZXF1ZXN0X2lkGAEgASgJUglyZXF1ZXN0SWQSFA'
    'oFdGl0bGUYAiABKAlSBXRpdGxlEiEKDGRpc3BsYXlfbmFtZRgDIAEoCVILZGlzcGxheU5hbWU=');

@$core.Deprecated('Use createSessionResponseDescriptor instead')
const CreateSessionResponse$json = {
  '1': 'CreateSessionResponse',
  '2': [
    {
      '1': 'session',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'session'
    },
    {'1': 'join_code', '3': 2, '4': 1, '5': 9, '10': 'joinCode'},
  ],
};

/// Descriptor for `CreateSessionResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List createSessionResponseDescriptor = $convert.base64Decode(
    'ChVDcmVhdGVTZXNzaW9uUmVzcG9uc2USNAoHc2Vzc2lvbhgBIAEoCzIaLmRla2tpLmNhcmQudj'
    'EuU2Vzc2lvblZpZXdSB3Nlc3Npb24SGwoJam9pbl9jb2RlGAIgASgJUghqb2luQ29kZQ==');

@$core.Deprecated('Use resolveInviteRequestDescriptor instead')
const ResolveInviteRequest$json = {
  '1': 'ResolveInviteRequest',
  '2': [
    {'1': 'join_code', '3': 1, '4': 1, '5': 9, '10': 'joinCode'},
  ],
};

/// Descriptor for `ResolveInviteRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List resolveInviteRequestDescriptor =
    $convert.base64Decode(
        'ChRSZXNvbHZlSW52aXRlUmVxdWVzdBIbCglqb2luX2NvZGUYASABKAlSCGpvaW5Db2Rl');

@$core.Deprecated('Use resolveInviteResponseDescriptor instead')
const ResolveInviteResponse$json = {
  '1': 'ResolveInviteResponse',
  '2': [
    {'1': 'title', '3': 1, '4': 1, '5': 9, '10': 'title'},
    {
      '1': 'authority',
      '3': 2,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Authority',
      '10': 'authority'
    },
  ],
};

/// Descriptor for `ResolveInviteResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List resolveInviteResponseDescriptor = $convert.base64Decode(
    'ChVSZXNvbHZlSW52aXRlUmVzcG9uc2USFAoFdGl0bGUYASABKAlSBXRpdGxlEjYKCWF1dGhvcm'
    'l0eRgCIAEoDjIYLmRla2tpLmNhcmQudjEuQXV0aG9yaXR5UglhdXRob3JpdHk=');

@$core.Deprecated('Use joinSessionRequestDescriptor instead')
const JoinSessionRequest$json = {
  '1': 'JoinSessionRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'join_code', '3': 2, '4': 1, '5': 9, '10': 'joinCode'},
    {'1': 'display_name', '3': 3, '4': 1, '5': 9, '10': 'displayName'},
  ],
};

/// Descriptor for `JoinSessionRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List joinSessionRequestDescriptor = $convert.base64Decode(
    'ChJKb2luU2Vzc2lvblJlcXVlc3QSHQoKcmVxdWVzdF9pZBgBIAEoCVIJcmVxdWVzdElkEhsKCW'
    'pvaW5fY29kZRgCIAEoCVIIam9pbkNvZGUSIQoMZGlzcGxheV9uYW1lGAMgASgJUgtkaXNwbGF5'
    'TmFtZQ==');

@$core.Deprecated('Use joinSessionResponseDescriptor instead')
const JoinSessionResponse$json = {
  '1': 'JoinSessionResponse',
  '2': [
    {
      '1': 'session',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'session'
    },
  ],
};

/// Descriptor for `JoinSessionResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List joinSessionResponseDescriptor = $convert.base64Decode(
    'ChNKb2luU2Vzc2lvblJlc3BvbnNlEjQKB3Nlc3Npb24YASABKAsyGi5kZWtraS5jYXJkLnYxLl'
    'Nlc3Npb25WaWV3UgdzZXNzaW9u');

@$core.Deprecated('Use getRuleCatalogRequestDescriptor instead')
const GetRuleCatalogRequest$json = {
  '1': 'GetRuleCatalogRequest',
};

/// Descriptor for `GetRuleCatalogRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getRuleCatalogRequestDescriptor =
    $convert.base64Decode('ChVHZXRSdWxlQ2F0YWxvZ1JlcXVlc3Q=');

@$core.Deprecated('Use getRuleCatalogResponseDescriptor instead')
const GetRuleCatalogResponse$json = {
  '1': 'GetRuleCatalogResponse',
  '2': [
    {
      '1': 'options',
      '3': 1,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.RuleOption',
      '10': 'options'
    },
  ],
};

/// Descriptor for `GetRuleCatalogResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getRuleCatalogResponseDescriptor =
    $convert.base64Decode(
        'ChZHZXRSdWxlQ2F0YWxvZ1Jlc3BvbnNlEjMKB29wdGlvbnMYASADKAsyGS5kZWtraS5jYXJkLn'
        'YxLlJ1bGVPcHRpb25SB29wdGlvbnM=');

@$core.Deprecated('Use ruleOptionDescriptor instead')
const RuleOption$json = {
  '1': 'RuleOption',
  '2': [
    {
      '1': 'defaults',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'defaults'
    },
    {'1': 'min_players', '3': 2, '4': 1, '5': 13, '10': 'minPlayers'},
    {'1': 'max_players', '3': 3, '4': 1, '5': 13, '10': 'maxPlayers'},
    {'1': 'uses_betting', '3': 4, '4': 1, '5': 8, '10': 'usesBetting'},
  ],
};

/// Descriptor for `RuleOption`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List ruleOptionDescriptor = $convert.base64Decode(
    'CgpSdWxlT3B0aW9uEjQKCGRlZmF1bHRzGAEgASgLMhguZGVra2kuY2FyZC52MS5HYW1lUnVsZX'
    'NSCGRlZmF1bHRzEh8KC21pbl9wbGF5ZXJzGAIgASgNUgptaW5QbGF5ZXJzEh8KC21heF9wbGF5'
    'ZXJzGAMgASgNUgptYXhQbGF5ZXJzEiEKDHVzZXNfYmV0dGluZxgEIAEoCFILdXNlc0JldHRpbm'
    'c=');

@$core.Deprecated('Use getSessionRequestDescriptor instead')
const GetSessionRequest$json = {
  '1': 'GetSessionRequest',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
  ],
};

/// Descriptor for `GetSessionRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getSessionRequestDescriptor = $convert.base64Decode(
    'ChFHZXRTZXNzaW9uUmVxdWVzdBIdCgpzZXNzaW9uX2lkGAEgASgJUglzZXNzaW9uSWQ=');

@$core.Deprecated('Use reportNameRequestDescriptor instead')
const ReportNameRequest$json = {
  '1': 'ReportNameRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'session_id', '3': 2, '4': 1, '5': 9, '10': 'sessionId'},
    {
      '1': 'reported_member_id',
      '3': 3,
      '4': 1,
      '5': 9,
      '10': 'reportedMemberId'
    },
    {
      '1': 'reason',
      '3': 4,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.ReportReason',
      '10': 'reason'
    },
    {'1': 'detail', '3': 5, '4': 1, '5': 9, '10': 'detail'},
  ],
};

/// Descriptor for `ReportNameRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List reportNameRequestDescriptor = $convert.base64Decode(
    'ChFSZXBvcnROYW1lUmVxdWVzdBIdCgpyZXF1ZXN0X2lkGAEgASgJUglyZXF1ZXN0SWQSHQoKc2'
    'Vzc2lvbl9pZBgCIAEoCVIJc2Vzc2lvbklkEiwKEnJlcG9ydGVkX21lbWJlcl9pZBgDIAEoCVIQ'
    'cmVwb3J0ZWRNZW1iZXJJZBIzCgZyZWFzb24YBCABKA4yGy5kZWtraS5jYXJkLnYxLlJlcG9ydF'
    'JlYXNvblIGcmVhc29uEhYKBmRldGFpbBgFIAEoCVIGZGV0YWls');

@$core.Deprecated('Use reportNameResponseDescriptor instead')
const ReportNameResponse$json = {
  '1': 'ReportNameResponse',
  '2': [
    {'1': 'report_id', '3': 1, '4': 1, '5': 9, '10': 'reportId'},
  ],
};

/// Descriptor for `ReportNameResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List reportNameResponseDescriptor =
    $convert.base64Decode(
        'ChJSZXBvcnROYW1lUmVzcG9uc2USGwoJcmVwb3J0X2lkGAEgASgJUghyZXBvcnRJZA==');

@$core.Deprecated('Use blockMemberRequestDescriptor instead')
const BlockMemberRequest$json = {
  '1': 'BlockMemberRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'session_id', '3': 2, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'member_id', '3': 3, '4': 1, '5': 9, '10': 'memberId'},
  ],
};

/// Descriptor for `BlockMemberRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List blockMemberRequestDescriptor = $convert.base64Decode(
    'ChJCbG9ja01lbWJlclJlcXVlc3QSHQoKcmVxdWVzdF9pZBgBIAEoCVIJcmVxdWVzdElkEh0KCn'
    'Nlc3Npb25faWQYAiABKAlSCXNlc3Npb25JZBIbCgltZW1iZXJfaWQYAyABKAlSCG1lbWJlcklk');

@$core.Deprecated('Use blockMemberResponseDescriptor instead')
const BlockMemberResponse$json = {
  '1': 'BlockMemberResponse',
  '2': [
    {'1': 'blocked', '3': 1, '4': 1, '5': 8, '10': 'blocked'},
  ],
};

/// Descriptor for `BlockMemberResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List blockMemberResponseDescriptor =
    $convert.base64Decode(
        'ChNCbG9ja01lbWJlclJlc3BvbnNlEhgKB2Jsb2NrZWQYASABKAhSB2Jsb2NrZWQ=');

@$core.Deprecated('Use unblockMemberRequestDescriptor instead')
const UnblockMemberRequest$json = {
  '1': 'UnblockMemberRequest',
  '2': [
    {'1': 'request_id', '3': 1, '4': 1, '5': 9, '10': 'requestId'},
    {'1': 'session_id', '3': 2, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'member_id', '3': 3, '4': 1, '5': 9, '10': 'memberId'},
  ],
};

/// Descriptor for `UnblockMemberRequest`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List unblockMemberRequestDescriptor = $convert.base64Decode(
    'ChRVbmJsb2NrTWVtYmVyUmVxdWVzdBIdCgpyZXF1ZXN0X2lkGAEgASgJUglyZXF1ZXN0SWQSHQ'
    'oKc2Vzc2lvbl9pZBgCIAEoCVIJc2Vzc2lvbklkEhsKCW1lbWJlcl9pZBgDIAEoCVIIbWVtYmVy'
    'SWQ=');

@$core.Deprecated('Use unblockMemberResponseDescriptor instead')
const UnblockMemberResponse$json = {
  '1': 'UnblockMemberResponse',
  '2': [
    {'1': 'blocked', '3': 1, '4': 1, '5': 8, '10': 'blocked'},
  ],
};

/// Descriptor for `UnblockMemberResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List unblockMemberResponseDescriptor =
    $convert.base64Decode(
        'ChVVbmJsb2NrTWVtYmVyUmVzcG9uc2USGAoHYmxvY2tlZBgBIAEoCFIHYmxvY2tlZA==');

@$core.Deprecated('Use getSessionResponseDescriptor instead')
const GetSessionResponse$json = {
  '1': 'GetSessionResponse',
  '2': [
    {
      '1': 'session',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.SessionView',
      '10': 'session'
    },
  ],
};

/// Descriptor for `GetSessionResponse`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List getSessionResponseDescriptor = $convert.base64Decode(
    'ChJHZXRTZXNzaW9uUmVzcG9uc2USNAoHc2Vzc2lvbhgBIAEoCzIaLmRla2tpLmNhcmQudjEuU2'
    'Vzc2lvblZpZXdSB3Nlc3Npb24=');

@$core.Deprecated('Use sessionViewDescriptor instead')
const SessionView$json = {
  '1': 'SessionView',
  '2': [
    {'1': 'session_id', '3': 1, '4': 1, '5': 9, '10': 'sessionId'},
    {'1': 'title', '3': 2, '4': 1, '5': 9, '10': 'title'},
    {'1': 'state_version', '3': 3, '4': 1, '5': 4, '10': 'stateVersion'},
    {'1': 'event_cursor', '3': 4, '4': 1, '5': 4, '10': 'eventCursor'},
    {'1': 'authority_epoch', '3': 5, '4': 1, '5': 4, '10': 'authorityEpoch'},
    {
      '1': 'authority',
      '3': 6,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Authority',
      '10': 'authority'
    },
    {
      '1': 'phase',
      '3': 7,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Phase',
      '10': 'phase'
    },
    {'1': 'owner_member_id', '3': 8, '4': 1, '5': 9, '10': 'ownerMemberId'},
    {'1': 'viewer_member_id', '3': 9, '4': 1, '5': 9, '10': 'viewerMemberId'},
    {
      '1': 'members',
      '3': 10,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.MemberView',
      '10': 'members'
    },
    {
      '1': 'selected_rules',
      '3': 11,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'selectedRules'
    },
    {
      '1': 'active_hand',
      '3': 12,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.HandView',
      '10': 'activeHand'
    },
    {
      '1': 'join_code',
      '3': 13,
      '4': 1,
      '5': 9,
      '9': 0,
      '10': 'joinCode',
      '17': true
    },
    {'1': 'default_stack', '3': 14, '4': 1, '5': 4, '10': 'defaultStack'},
    {
      '1': 'game_run_id',
      '3': 15,
      '4': 1,
      '5': 9,
      '9': 1,
      '10': 'gameRunId',
      '17': true
    },
    {
      '1': 'game_scores',
      '3': 16,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.GameScore',
      '10': 'gameScores'
    },
    {
      '1': 'leader_member_id',
      '3': 17,
      '4': 1,
      '5': 9,
      '9': 2,
      '10': 'leaderMemberId',
      '17': true
    },
    {
      '1': 'saved_run_scores',
      '3': 18,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.SavedRunScore',
      '10': 'savedRunScores'
    },
    {
      '1': 'turn_timer_seconds',
      '3': 19,
      '4': 1,
      '5': 13,
      '9': 3,
      '10': 'turnTimerSeconds',
      '17': true
    },
    {
      '1': 'chip_limits',
      '3': 20,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.ChipLimits',
      '10': 'chipLimits'
    },
    {'1': 'computer_seats', '3': 21, '4': 3, '5': 13, '10': 'computerSeats'},
  ],
  '8': [
    {'1': '_join_code'},
    {'1': '_game_run_id'},
    {'1': '_leader_member_id'},
    {'1': '_turn_timer_seconds'},
  ],
};

/// Descriptor for `SessionView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List sessionViewDescriptor = $convert.base64Decode(
    'CgtTZXNzaW9uVmlldxIdCgpzZXNzaW9uX2lkGAEgASgJUglzZXNzaW9uSWQSFAoFdGl0bGUYAi'
    'ABKAlSBXRpdGxlEiMKDXN0YXRlX3ZlcnNpb24YAyABKARSDHN0YXRlVmVyc2lvbhIhCgxldmVu'
    'dF9jdXJzb3IYBCABKARSC2V2ZW50Q3Vyc29yEicKD2F1dGhvcml0eV9lcG9jaBgFIAEoBFIOYX'
    'V0aG9yaXR5RXBvY2gSNgoJYXV0aG9yaXR5GAYgASgOMhguZGVra2kuY2FyZC52MS5BdXRob3Jp'
    'dHlSCWF1dGhvcml0eRIqCgVwaGFzZRgHIAEoDjIULmRla2tpLmNhcmQudjEuUGhhc2VSBXBoYX'
    'NlEiYKD293bmVyX21lbWJlcl9pZBgIIAEoCVINb3duZXJNZW1iZXJJZBIoChB2aWV3ZXJfbWVt'
    'YmVyX2lkGAkgASgJUg52aWV3ZXJNZW1iZXJJZBIzCgdtZW1iZXJzGAogAygLMhkuZGVra2kuY2'
    'FyZC52MS5NZW1iZXJWaWV3UgdtZW1iZXJzEj8KDnNlbGVjdGVkX3J1bGVzGAsgASgLMhguZGVr'
    'a2kuY2FyZC52MS5HYW1lUnVsZXNSDXNlbGVjdGVkUnVsZXMSOAoLYWN0aXZlX2hhbmQYDCABKA'
    'syFy5kZWtraS5jYXJkLnYxLkhhbmRWaWV3UgphY3RpdmVIYW5kEiAKCWpvaW5fY29kZRgNIAEo'
    'CUgAUghqb2luQ29kZYgBARIjCg1kZWZhdWx0X3N0YWNrGA4gASgEUgxkZWZhdWx0U3RhY2sSIw'
    'oLZ2FtZV9ydW5faWQYDyABKAlIAVIJZ2FtZVJ1bklkiAEBEjkKC2dhbWVfc2NvcmVzGBAgAygL'
    'MhguZGVra2kuY2FyZC52MS5HYW1lU2NvcmVSCmdhbWVTY29yZXMSLQoQbGVhZGVyX21lbWJlcl'
    '9pZBgRIAEoCUgCUg5sZWFkZXJNZW1iZXJJZIgBARJGChBzYXZlZF9ydW5fc2NvcmVzGBIgAygL'
    'MhwuZGVra2kuY2FyZC52MS5TYXZlZFJ1blNjb3JlUg5zYXZlZFJ1blNjb3JlcxIxChJ0dXJuX3'
    'RpbWVyX3NlY29uZHMYEyABKA1IA1IQdHVyblRpbWVyU2Vjb25kc4gBARI6CgtjaGlwX2xpbWl0'
    'cxgUIAEoCzIZLmRla2tpLmNhcmQudjEuQ2hpcExpbWl0c1IKY2hpcExpbWl0cxIlCg5jb21wdX'
    'Rlcl9zZWF0cxgVIAMoDVINY29tcHV0ZXJTZWF0c0IMCgpfam9pbl9jb2RlQg4KDF9nYW1lX3J1'
    'bl9pZEITChFfbGVhZGVyX21lbWJlcl9pZEIVChNfdHVybl90aW1lcl9zZWNvbmRz');

@$core.Deprecated('Use chipLimitsDescriptor instead')
const ChipLimits$json = {
  '1': 'ChipLimits',
  '2': [
    {'1': 'table_maximum', '3': 1, '4': 1, '5': 4, '10': 'tableMaximum'},
    {'1': 'ceiling', '3': 2, '4': 1, '5': 4, '10': 'ceiling'},
    {'1': 'issued', '3': 3, '4': 1, '5': 4, '10': 'issued'},
  ],
};

/// Descriptor for `ChipLimits`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List chipLimitsDescriptor = $convert.base64Decode(
    'CgpDaGlwTGltaXRzEiMKDXRhYmxlX21heGltdW0YASABKARSDHRhYmxlTWF4aW11bRIYCgdjZW'
    'lsaW5nGAIgASgEUgdjZWlsaW5nEhYKBmlzc3VlZBgDIAEoBFIGaXNzdWVk');

@$core.Deprecated('Use savedRunScoreDescriptor instead')
const SavedRunScore$json = {
  '1': 'SavedRunScore',
  '2': [
    {
      '1': 'game',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.dekki.card.v1.Game',
      '10': 'game'
    },
    {
      '1': 'scores',
      '3': 2,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.GameScore',
      '10': 'scores'
    },
  ],
};

/// Descriptor for `SavedRunScore`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List savedRunScoreDescriptor = $convert.base64Decode(
    'Cg1TYXZlZFJ1blNjb3JlEicKBGdhbWUYASABKA4yEy5kZWtraS5jYXJkLnYxLkdhbWVSBGdhbW'
    'USMAoGc2NvcmVzGAIgAygLMhguZGVra2kuY2FyZC52MS5HYW1lU2NvcmVSBnNjb3Jlcw==');

@$core.Deprecated('Use memberViewDescriptor instead')
const MemberView$json = {
  '1': 'MemberView',
  '2': [
    {'1': 'member_id', '3': 1, '4': 1, '5': 9, '10': 'memberId'},
    {'1': 'display_name', '3': 2, '4': 1, '5': 9, '10': 'displayName'},
    {
      '1': 'seat_number',
      '3': 3,
      '4': 1,
      '5': 13,
      '9': 0,
      '10': 'seatNumber',
      '17': true
    },
    {'1': 'stack', '3': 4, '4': 1, '5': 4, '10': 'stack'},
    {'1': 'ready', '3': 5, '4': 1, '5': 8, '10': 'ready'},
    {'1': 'away', '3': 6, '4': 1, '5': 8, '10': 'away'},
    {'1': 'blocked_by_viewer', '3': 7, '4': 1, '5': 8, '10': 'blockedByViewer'},
  ],
  '8': [
    {'1': '_seat_number'},
  ],
};

/// Descriptor for `MemberView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List memberViewDescriptor = $convert.base64Decode(
    'CgpNZW1iZXJWaWV3EhsKCW1lbWJlcl9pZBgBIAEoCVIIbWVtYmVySWQSIQoMZGlzcGxheV9uYW'
    '1lGAIgASgJUgtkaXNwbGF5TmFtZRIkCgtzZWF0X251bWJlchgDIAEoDUgAUgpzZWF0TnVtYmVy'
    'iAEBEhQKBXN0YWNrGAQgASgEUgVzdGFjaxIUCgVyZWFkeRgFIAEoCFIFcmVhZHkSEgoEYXdheR'
    'gGIAEoCFIEYXdheRIqChFibG9ja2VkX2J5X3ZpZXdlchgHIAEoCFIPYmxvY2tlZEJ5Vmlld2Vy'
    'Qg4KDF9zZWF0X251bWJlcg==');

@$core.Deprecated('Use handViewDescriptor instead')
const HandView$json = {
  '1': 'HandView',
  '2': [
    {'1': 'hand_id', '3': 1, '4': 1, '5': 9, '10': 'handId'},
    {
      '1': 'rules',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.GameRules',
      '10': 'rules'
    },
    {'1': 'stage', '3': 3, '4': 1, '5': 9, '10': 'stage'},
    {
      '1': 'acting_member_id',
      '3': 4,
      '4': 1,
      '5': 9,
      '9': 0,
      '10': 'actingMemberId',
      '17': true
    },
    {
      '1': 'own_cards',
      '3': 5,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'ownCards'
    },
    {
      '1': 'board',
      '3': 6,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Card',
      '10': 'board'
    },
    {
      '1': 'current_play',
      '3': 7,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.PlayedCards',
      '10': 'currentPlay'
    },
    {
      '1': 'legal_actions',
      '3': 8,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.LegalAction',
      '10': 'legalActions'
    },
    {
      '1': 'pots',
      '3': 9,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.Pot',
      '10': 'pots'
    },
    {
      '1': 'shuffle_commitment',
      '3': 10,
      '4': 1,
      '5': 12,
      '10': 'shuffleCommitment'
    },
    {
      '1': 'street_commitments',
      '3': 11,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.MemberAmount',
      '10': 'streetCommitments'
    },
    {
      '1': 'scores',
      '3': 12,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.GameScore',
      '10': 'scores'
    },
    {'1': 'game_run_id', '3': 13, '4': 1, '5': 9, '10': 'gameRunId'},
    {
      '1': 'turn_deadline_unix_ms',
      '3': 14,
      '4': 1,
      '5': 4,
      '9': 1,
      '10': 'turnDeadlineUnixMs',
      '17': true
    },
    {
      '1': 'folded_member_ids',
      '3': 15,
      '4': 3,
      '5': 9,
      '10': 'foldedMemberIds'
    },
    {
      '1': 'hand_contributions',
      '3': 16,
      '4': 3,
      '5': 11,
      '6': '.dekki.card.v1.MemberAmount',
      '10': 'handContributions'
    },
    {
      '1': 'acting_seat_number',
      '3': 17,
      '4': 1,
      '5': 13,
      '9': 2,
      '10': 'actingSeatNumber',
      '17': true
    },
  ],
  '8': [
    {'1': '_acting_member_id'},
    {'1': '_turn_deadline_unix_ms'},
    {'1': '_acting_seat_number'},
  ],
};

/// Descriptor for `HandView`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List handViewDescriptor = $convert.base64Decode(
    'CghIYW5kVmlldxIXCgdoYW5kX2lkGAEgASgJUgZoYW5kSWQSLgoFcnVsZXMYAiABKAsyGC5kZW'
    'traS5jYXJkLnYxLkdhbWVSdWxlc1IFcnVsZXMSFAoFc3RhZ2UYAyABKAlSBXN0YWdlEi0KEGFj'
    'dGluZ19tZW1iZXJfaWQYBCABKAlIAFIOYWN0aW5nTWVtYmVySWSIAQESMAoJb3duX2NhcmRzGA'
    'UgAygLMhMuZGVra2kuY2FyZC52MS5DYXJkUghvd25DYXJkcxIpCgVib2FyZBgGIAMoCzITLmRl'
    'a2tpLmNhcmQudjEuQ2FyZFIFYm9hcmQSPQoMY3VycmVudF9wbGF5GAcgAygLMhouZGVra2kuY2'
    'FyZC52MS5QbGF5ZWRDYXJkc1ILY3VycmVudFBsYXkSPwoNbGVnYWxfYWN0aW9ucxgIIAMoCzIa'
    'LmRla2tpLmNhcmQudjEuTGVnYWxBY3Rpb25SDGxlZ2FsQWN0aW9ucxImCgRwb3RzGAkgAygLMh'
    'IuZGVra2kuY2FyZC52MS5Qb3RSBHBvdHMSLQoSc2h1ZmZsZV9jb21taXRtZW50GAogASgMUhFz'
    'aHVmZmxlQ29tbWl0bWVudBJKChJzdHJlZXRfY29tbWl0bWVudHMYCyADKAsyGy5kZWtraS5jYX'
    'JkLnYxLk1lbWJlckFtb3VudFIRc3RyZWV0Q29tbWl0bWVudHMSMAoGc2NvcmVzGAwgAygLMhgu'
    'ZGVra2kuY2FyZC52MS5HYW1lU2NvcmVSBnNjb3JlcxIeCgtnYW1lX3J1bl9pZBgNIAEoCVIJZ2'
    'FtZVJ1bklkEjYKFXR1cm5fZGVhZGxpbmVfdW5peF9tcxgOIAEoBEgBUhJ0dXJuRGVhZGxpbmVV'
    'bml4TXOIAQESKgoRZm9sZGVkX21lbWJlcl9pZHMYDyADKAlSD2ZvbGRlZE1lbWJlcklkcxJKCh'
    'JoYW5kX2NvbnRyaWJ1dGlvbnMYECADKAsyGy5kZWtraS5jYXJkLnYxLk1lbWJlckFtb3VudFIR'
    'aGFuZENvbnRyaWJ1dGlvbnMSMQoSYWN0aW5nX3NlYXRfbnVtYmVyGBEgASgNSAJSEGFjdGluZ1'
    'NlYXROdW1iZXKIAQFCEwoRX2FjdGluZ19tZW1iZXJfaWRCGAoWX3R1cm5fZGVhZGxpbmVfdW5p'
    'eF9tc0IVChNfYWN0aW5nX3NlYXRfbnVtYmVy');

@$core.Deprecated('Use legalActionDescriptor instead')
const LegalAction$json = {
  '1': 'LegalAction',
  '2': [
    {
      '1': 'play_cards',
      '3': 1,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardSelection',
      '9': 0,
      '10': 'playCards'
    },
    {
      '1': 'pass_cards',
      '3': 2,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardSelection',
      '9': 0,
      '10': 'passCards'
    },
    {
      '1': 'pass_turn',
      '3': 3,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'passTurn'
    },
    {
      '1': 'choose_trump',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.TrumpOptions',
      '9': 0,
      '10': 'chooseTrump'
    },
    {
      '1': 'discard',
      '3': 5,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CardSelection',
      '9': 0,
      '10': 'discard'
    },
    {
      '1': 'check',
      '3': 6,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'check'
    },
    {
      '1': 'call',
      '3': 7,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.CallOption',
      '9': 0,
      '10': 'call'
    },
    {
      '1': 'wager',
      '3': 8,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.WagerOption',
      '9': 0,
      '10': 'wager'
    },
    {
      '1': 'fold',
      '3': 9,
      '4': 1,
      '5': 11,
      '6': '.dekki.card.v1.Empty',
      '9': 0,
      '10': 'fold'
    },
    {
      '1': 'all_in',
      '3': 10,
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

/// Descriptor for `LegalAction`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List legalActionDescriptor = $convert.base64Decode(
    'CgtMZWdhbEFjdGlvbhI9CgpwbGF5X2NhcmRzGAEgASgLMhwuZGVra2kuY2FyZC52MS5DYXJkU2'
    'VsZWN0aW9uSABSCXBsYXlDYXJkcxI9CgpwYXNzX2NhcmRzGAIgASgLMhwuZGVra2kuY2FyZC52'
    'MS5DYXJkU2VsZWN0aW9uSABSCXBhc3NDYXJkcxIzCglwYXNzX3R1cm4YAyABKAsyFC5kZWtraS'
    '5jYXJkLnYxLkVtcHR5SABSCHBhc3NUdXJuEkAKDGNob29zZV90cnVtcBgEIAEoCzIbLmRla2tp'
    'LmNhcmQudjEuVHJ1bXBPcHRpb25zSABSC2Nob29zZVRydW1wEjgKB2Rpc2NhcmQYBSABKAsyHC'
    '5kZWtraS5jYXJkLnYxLkNhcmRTZWxlY3Rpb25IAFIHZGlzY2FyZBIsCgVjaGVjaxgGIAEoCzIU'
    'LmRla2tpLmNhcmQudjEuRW1wdHlIAFIFY2hlY2sSLwoEY2FsbBgHIAEoCzIZLmRla2tpLmNhcm'
    'QudjEuQ2FsbE9wdGlvbkgAUgRjYWxsEjIKBXdhZ2VyGAggASgLMhouZGVra2kuY2FyZC52MS5X'
    'YWdlck9wdGlvbkgAUgV3YWdlchIqCgRmb2xkGAkgASgLMhQuZGVra2kuY2FyZC52MS5FbXB0eU'
    'gAUgRmb2xkEjMKBmFsbF9pbhgKIAEoCzIaLmRla2tpLmNhcmQudjEuQWxsSW5PcHRpb25IAFIF'
    'YWxsSW5CCAoGYWN0aW9u');
