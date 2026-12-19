//
//  Generated code. Do not modify.
//  source: dekki/card/v1/service.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

import 'big_two.pbjson.dart' as $4;
import 'commands.pbjson.dart' as $7;
import 'common.pbjson.dart' as $1;
import 'euchre.pbjson.dart' as $5;
import 'hearts.pbjson.dart' as $3;
import 'history.pbjson.dart' as $8;
import 'holdem.pbjson.dart' as $2;
import 'table.pbjson.dart' as $6;

const $core.Map<$core.String, $core.dynamic> CardTableServiceBase$json = {
  '1': 'CardTableService',
  '2': [
    {
      '1': 'CreateSession',
      '2': '.dekki.card.v1.CreateSessionRequest',
      '3': '.dekki.card.v1.CreateSessionResponse'
    },
    {
      '1': 'ResolveInvite',
      '2': '.dekki.card.v1.ResolveInviteRequest',
      '3': '.dekki.card.v1.ResolveInviteResponse'
    },
    {
      '1': 'JoinSession',
      '2': '.dekki.card.v1.JoinSessionRequest',
      '3': '.dekki.card.v1.JoinSessionResponse'
    },
    {
      '1': 'GetRuleCatalog',
      '2': '.dekki.card.v1.GetRuleCatalogRequest',
      '3': '.dekki.card.v1.GetRuleCatalogResponse'
    },
    {
      '1': 'GetSession',
      '2': '.dekki.card.v1.GetSessionRequest',
      '3': '.dekki.card.v1.GetSessionResponse'
    },
    {
      '1': 'ApplyCommand',
      '2': '.dekki.card.v1.ApplyCommandRequest',
      '3': '.dekki.card.v1.ApplyCommandResponse'
    },
    {
      '1': 'ReadEvents',
      '2': '.dekki.card.v1.ReadEventsRequest',
      '3': '.dekki.card.v1.ReadEventsResponse'
    },
    {
      '1': 'ReportName',
      '2': '.dekki.card.v1.ReportNameRequest',
      '3': '.dekki.card.v1.ReportNameResponse'
    },
    {
      '1': 'BlockMember',
      '2': '.dekki.card.v1.BlockMemberRequest',
      '3': '.dekki.card.v1.BlockMemberResponse'
    },
    {
      '1': 'UnblockMember',
      '2': '.dekki.card.v1.UnblockMemberRequest',
      '3': '.dekki.card.v1.UnblockMemberResponse'
    },
    {
      '1': 'ListMySessions',
      '2': '.dekki.card.v1.ListMySessionsRequest',
      '3': '.dekki.card.v1.ListMySessionsResponse'
    },
    {
      '1': 'ListHands',
      '2': '.dekki.card.v1.ListHandsRequest',
      '3': '.dekki.card.v1.ListHandsResponse'
    },
    {
      '1': 'GetHand',
      '2': '.dekki.card.v1.GetHandRequest',
      '3': '.dekki.card.v1.GetHandResponse'
    },
    {
      '1': 'ListChipEntries',
      '2': '.dekki.card.v1.ListChipEntriesRequest',
      '3': '.dekki.card.v1.ListChipEntriesResponse'
    },
  ],
};

@$core.Deprecated('Use cardTableServiceDescriptor instead')
const $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
    CardTableServiceBase$messageJson = {
  '.dekki.card.v1.CreateSessionRequest': $6.CreateSessionRequest$json,
  '.dekki.card.v1.CreateSessionResponse': $6.CreateSessionResponse$json,
  '.dekki.card.v1.SessionView': $6.SessionView$json,
  '.dekki.card.v1.MemberView': $6.MemberView$json,
  '.dekki.card.v1.GameRules': $6.GameRules$json,
  '.dekki.card.v1.HoldEmRules': $2.HoldEmRules$json,
  '.dekki.card.v1.HeartsRules': $3.HeartsRules$json,
  '.dekki.card.v1.BigTwoRules': $4.BigTwoRules$json,
  '.dekki.card.v1.EuchreRules': $5.EuchreRules$json,
  '.dekki.card.v1.HandView': $6.HandView$json,
  '.dekki.card.v1.Card': $1.Card$json,
  '.dekki.card.v1.PlayedCards': $1.PlayedCards$json,
  '.dekki.card.v1.LegalAction': $6.LegalAction$json,
  '.dekki.card.v1.CardSelection': $1.CardSelection$json,
  '.dekki.card.v1.Empty': $1.Empty$json,
  '.dekki.card.v1.TrumpOptions': $5.TrumpOptions$json,
  '.dekki.card.v1.CallOption': $2.CallOption$json,
  '.dekki.card.v1.WagerOption': $2.WagerOption$json,
  '.dekki.card.v1.AllInOption': $2.AllInOption$json,
  '.dekki.card.v1.Pot': $2.Pot$json,
  '.dekki.card.v1.MemberAmount': $1.MemberAmount$json,
  '.dekki.card.v1.GameScore': $1.GameScore$json,
  '.dekki.card.v1.SavedRunScore': $6.SavedRunScore$json,
  '.dekki.card.v1.ChipLimits': $6.ChipLimits$json,
  '.dekki.card.v1.ResolveInviteRequest': $6.ResolveInviteRequest$json,
  '.dekki.card.v1.ResolveInviteResponse': $6.ResolveInviteResponse$json,
  '.dekki.card.v1.JoinSessionRequest': $6.JoinSessionRequest$json,
  '.dekki.card.v1.JoinSessionResponse': $6.JoinSessionResponse$json,
  '.dekki.card.v1.GetRuleCatalogRequest': $6.GetRuleCatalogRequest$json,
  '.dekki.card.v1.GetRuleCatalogResponse': $6.GetRuleCatalogResponse$json,
  '.dekki.card.v1.RuleOption': $6.RuleOption$json,
  '.dekki.card.v1.GetSessionRequest': $6.GetSessionRequest$json,
  '.dekki.card.v1.GetSessionResponse': $6.GetSessionResponse$json,
  '.dekki.card.v1.ApplyCommandRequest': $7.ApplyCommandRequest$json,
  '.dekki.card.v1.SeatChange': $7.SeatChange$json,
  '.dekki.card.v1.SetReady': $7.SetReady$json,
  '.dekki.card.v1.AdjustStack': $7.AdjustStack$json,
  '.dekki.card.v1.TurnCommand': $7.TurnCommand$json,
  '.dekki.card.v1.HeartsCommand': $3.HeartsCommand$json,
  '.dekki.card.v1.CardList': $1.CardList$json,
  '.dekki.card.v1.HoldEmCommand': $2.HoldEmCommand$json,
  '.dekki.card.v1.BigTwoCommand': $4.BigTwoCommand$json,
  '.dekki.card.v1.EuchreCommand': $5.EuchreCommand$json,
  '.dekki.card.v1.TrumpChoice': $5.TrumpChoice$json,
  '.dekki.card.v1.BulkAdjustStack': $7.BulkAdjustStack$json,
  '.dekki.card.v1.RemoveMember': $7.RemoveMember$json,
  '.dekki.card.v1.MoveDeal': $7.MoveDeal$json,
  '.dekki.card.v1.SetEuchreConfig': $7.SetEuchreConfig$json,
  '.dekki.card.v1.SetBigTwoConfig': $7.SetBigTwoConfig$json,
  '.dekki.card.v1.SetTurnTimer': $7.SetTurnTimer$json,
  '.dekki.card.v1.ComputerSeatChange': $7.ComputerSeatChange$json,
  '.dekki.card.v1.ApplyCommandResponse': $7.ApplyCommandResponse$json,
  '.dekki.card.v1.ReadEventsRequest': $8.ReadEventsRequest$json,
  '.dekki.card.v1.ReadEventsResponse': $8.ReadEventsResponse$json,
  '.dekki.card.v1.EventView': $8.EventView$json,
  '.dekki.card.v1.GameSelected': $8.GameSelected$json,
  '.dekki.card.v1.HandStarted': $8.HandStarted$json,
  '.dekki.card.v1.CardsDealt': $8.CardsDealt$json,
  '.dekki.card.v1.BettingEvent': $2.BettingEvent$json,
  '.dekki.card.v1.HandCompleted': $8.HandCompleted$json,
  '.dekki.card.v1.HandSummary': $8.HandSummary$json,
  '.dekki.card.v1.ChipEntry': $8.ChipEntry$json,
  '.dekki.card.v1.SessionChanged': $8.SessionChanged$json,
  '.dekki.card.v1.RuleProgress': $8.RuleProgress$json,
  '.dekki.card.v1.CardsRevealed': $8.CardsRevealed$json,
  '.dekki.card.v1.PrivateCardMove': $8.PrivateCardMove$json,
  '.dekki.card.v1.ReportNameRequest': $6.ReportNameRequest$json,
  '.dekki.card.v1.ReportNameResponse': $6.ReportNameResponse$json,
  '.dekki.card.v1.BlockMemberRequest': $6.BlockMemberRequest$json,
  '.dekki.card.v1.BlockMemberResponse': $6.BlockMemberResponse$json,
  '.dekki.card.v1.UnblockMemberRequest': $6.UnblockMemberRequest$json,
  '.dekki.card.v1.UnblockMemberResponse': $6.UnblockMemberResponse$json,
  '.dekki.card.v1.ListMySessionsRequest': $8.ListMySessionsRequest$json,
  '.dekki.card.v1.ListMySessionsResponse': $8.ListMySessionsResponse$json,
  '.dekki.card.v1.SessionSummary': $8.SessionSummary$json,
  '.dekki.card.v1.ListHandsRequest': $8.ListHandsRequest$json,
  '.dekki.card.v1.ListHandsResponse': $8.ListHandsResponse$json,
  '.dekki.card.v1.GetHandRequest': $8.GetHandRequest$json,
  '.dekki.card.v1.GetHandResponse': $8.GetHandResponse$json,
  '.dekki.card.v1.ListChipEntriesRequest': $8.ListChipEntriesRequest$json,
  '.dekki.card.v1.ListChipEntriesResponse': $8.ListChipEntriesResponse$json,
};

/// Descriptor for `CardTableService`. Decode as a `google.protobuf.ServiceDescriptorProto`.
final $typed_data.Uint8List cardTableServiceDescriptor = $convert.base64Decode(
    'ChBDYXJkVGFibGVTZXJ2aWNlEloKDUNyZWF0ZVNlc3Npb24SIy5kZWtraS5jYXJkLnYxLkNyZW'
    'F0ZVNlc3Npb25SZXF1ZXN0GiQuZGVra2kuY2FyZC52MS5DcmVhdGVTZXNzaW9uUmVzcG9uc2US'
    'WgoNUmVzb2x2ZUludml0ZRIjLmRla2tpLmNhcmQudjEuUmVzb2x2ZUludml0ZVJlcXVlc3QaJC'
    '5kZWtraS5jYXJkLnYxLlJlc29sdmVJbnZpdGVSZXNwb25zZRJUCgtKb2luU2Vzc2lvbhIhLmRl'
    'a2tpLmNhcmQudjEuSm9pblNlc3Npb25SZXF1ZXN0GiIuZGVra2kuY2FyZC52MS5Kb2luU2Vzc2'
    'lvblJlc3BvbnNlEl0KDkdldFJ1bGVDYXRhbG9nEiQuZGVra2kuY2FyZC52MS5HZXRSdWxlQ2F0'
    'YWxvZ1JlcXVlc3QaJS5kZWtraS5jYXJkLnYxLkdldFJ1bGVDYXRhbG9nUmVzcG9uc2USUQoKR2'
    'V0U2Vzc2lvbhIgLmRla2tpLmNhcmQudjEuR2V0U2Vzc2lvblJlcXVlc3QaIS5kZWtraS5jYXJk'
    'LnYxLkdldFNlc3Npb25SZXNwb25zZRJXCgxBcHBseUNvbW1hbmQSIi5kZWtraS5jYXJkLnYxLk'
    'FwcGx5Q29tbWFuZFJlcXVlc3QaIy5kZWtraS5jYXJkLnYxLkFwcGx5Q29tbWFuZFJlc3BvbnNl'
    'ElEKClJlYWRFdmVudHMSIC5kZWtraS5jYXJkLnYxLlJlYWRFdmVudHNSZXF1ZXN0GiEuZGVra2'
    'kuY2FyZC52MS5SZWFkRXZlbnRzUmVzcG9uc2USUQoKUmVwb3J0TmFtZRIgLmRla2tpLmNhcmQu'
    'djEuUmVwb3J0TmFtZVJlcXVlc3QaIS5kZWtraS5jYXJkLnYxLlJlcG9ydE5hbWVSZXNwb25zZR'
    'JUCgtCbG9ja01lbWJlchIhLmRla2tpLmNhcmQudjEuQmxvY2tNZW1iZXJSZXF1ZXN0GiIuZGVr'
    'a2kuY2FyZC52MS5CbG9ja01lbWJlclJlc3BvbnNlEloKDVVuYmxvY2tNZW1iZXISIy5kZWtraS'
    '5jYXJkLnYxLlVuYmxvY2tNZW1iZXJSZXF1ZXN0GiQuZGVra2kuY2FyZC52MS5VbmJsb2NrTWVt'
    'YmVyUmVzcG9uc2USXQoOTGlzdE15U2Vzc2lvbnMSJC5kZWtraS5jYXJkLnYxLkxpc3RNeVNlc3'
    'Npb25zUmVxdWVzdBolLmRla2tpLmNhcmQudjEuTGlzdE15U2Vzc2lvbnNSZXNwb25zZRJOCglM'
    'aXN0SGFuZHMSHy5kZWtraS5jYXJkLnYxLkxpc3RIYW5kc1JlcXVlc3QaIC5kZWtraS5jYXJkLn'
    'YxLkxpc3RIYW5kc1Jlc3BvbnNlEkgKB0dldEhhbmQSHS5kZWtraS5jYXJkLnYxLkdldEhhbmRS'
    'ZXF1ZXN0Gh4uZGVra2kuY2FyZC52MS5HZXRIYW5kUmVzcG9uc2USYAoPTGlzdENoaXBFbnRyaW'
    'VzEiUuZGVra2kuY2FyZC52MS5MaXN0Q2hpcEVudHJpZXNSZXF1ZXN0GiYuZGVra2kuY2FyZC52'
    'MS5MaXN0Q2hpcEVudHJpZXNSZXNwb25zZQ==');
