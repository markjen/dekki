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

import 'big_two.pbjson.dart' as $3;
import 'commands.pbjson.dart' as $6;
import 'common.pbjson.dart' as $0;
import 'euchre.pbjson.dart' as $4;
import 'hearts.pbjson.dart' as $2;
import 'history.pbjson.dart' as $7;
import 'holdem.pbjson.dart' as $1;
import 'table.pbjson.dart' as $5;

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
  '.dekki.card.v1.CreateSessionRequest': $5.CreateSessionRequest$json,
  '.dekki.card.v1.CreateSessionResponse': $5.CreateSessionResponse$json,
  '.dekki.card.v1.SessionView': $5.SessionView$json,
  '.dekki.card.v1.MemberView': $5.MemberView$json,
  '.dekki.card.v1.GameRules': $5.GameRules$json,
  '.dekki.card.v1.HoldEmRules': $1.HoldEmRules$json,
  '.dekki.card.v1.HeartsRules': $2.HeartsRules$json,
  '.dekki.card.v1.BigTwoRules': $3.BigTwoRules$json,
  '.dekki.card.v1.EuchreRules': $4.EuchreRules$json,
  '.dekki.card.v1.HandView': $5.HandView$json,
  '.dekki.card.v1.Card': $0.Card$json,
  '.dekki.card.v1.PlayedCards': $0.PlayedCards$json,
  '.dekki.card.v1.LegalAction': $5.LegalAction$json,
  '.dekki.card.v1.CardSelection': $0.CardSelection$json,
  '.dekki.card.v1.Empty': $0.Empty$json,
  '.dekki.card.v1.TrumpOptions': $4.TrumpOptions$json,
  '.dekki.card.v1.CallOption': $1.CallOption$json,
  '.dekki.card.v1.WagerOption': $1.WagerOption$json,
  '.dekki.card.v1.AllInOption': $1.AllInOption$json,
  '.dekki.card.v1.Pot': $1.Pot$json,
  '.dekki.card.v1.MemberAmount': $0.MemberAmount$json,
  '.dekki.card.v1.GameScore': $0.GameScore$json,
  '.dekki.card.v1.ResolveInviteRequest': $5.ResolveInviteRequest$json,
  '.dekki.card.v1.ResolveInviteResponse': $5.ResolveInviteResponse$json,
  '.dekki.card.v1.JoinSessionRequest': $5.JoinSessionRequest$json,
  '.dekki.card.v1.JoinSessionResponse': $5.JoinSessionResponse$json,
  '.dekki.card.v1.GetRuleCatalogRequest': $5.GetRuleCatalogRequest$json,
  '.dekki.card.v1.GetRuleCatalogResponse': $5.GetRuleCatalogResponse$json,
  '.dekki.card.v1.RuleOption': $5.RuleOption$json,
  '.dekki.card.v1.GetSessionRequest': $5.GetSessionRequest$json,
  '.dekki.card.v1.GetSessionResponse': $5.GetSessionResponse$json,
  '.dekki.card.v1.ApplyCommandRequest': $6.ApplyCommandRequest$json,
  '.dekki.card.v1.SeatChange': $6.SeatChange$json,
  '.dekki.card.v1.SetReady': $6.SetReady$json,
  '.dekki.card.v1.AdjustStack': $6.AdjustStack$json,
  '.dekki.card.v1.TurnCommand': $6.TurnCommand$json,
  '.dekki.card.v1.CardList': $0.CardList$json,
  '.dekki.card.v1.TrumpChoice': $4.TrumpChoice$json,
  '.dekki.card.v1.HeartsCommand': $2.HeartsCommand$json,
  '.dekki.card.v1.HoldEmCommand': $1.HoldEmCommand$json,
  '.dekki.card.v1.BigTwoCommand': $3.BigTwoCommand$json,
  '.dekki.card.v1.EuchreCommand': $4.EuchreCommand$json,
  '.dekki.card.v1.BulkAdjustStack': $6.BulkAdjustStack$json,
  '.dekki.card.v1.ApplyCommandResponse': $6.ApplyCommandResponse$json,
  '.dekki.card.v1.ReadEventsRequest': $7.ReadEventsRequest$json,
  '.dekki.card.v1.ReadEventsResponse': $7.ReadEventsResponse$json,
  '.dekki.card.v1.EventView': $7.EventView$json,
  '.dekki.card.v1.GameSelected': $7.GameSelected$json,
  '.dekki.card.v1.HandStarted': $7.HandStarted$json,
  '.dekki.card.v1.CardsDealt': $7.CardsDealt$json,
  '.dekki.card.v1.BettingEvent': $1.BettingEvent$json,
  '.dekki.card.v1.HandCompleted': $7.HandCompleted$json,
  '.dekki.card.v1.HandSummary': $7.HandSummary$json,
  '.dekki.card.v1.ChipEntry': $7.ChipEntry$json,
  '.dekki.card.v1.SessionChanged': $7.SessionChanged$json,
  '.dekki.card.v1.RuleProgress': $7.RuleProgress$json,
  '.dekki.card.v1.CardsRevealed': $7.CardsRevealed$json,
  '.dekki.card.v1.PrivateCardMove': $7.PrivateCardMove$json,
  '.dekki.card.v1.ListMySessionsRequest': $7.ListMySessionsRequest$json,
  '.dekki.card.v1.ListMySessionsResponse': $7.ListMySessionsResponse$json,
  '.dekki.card.v1.SessionSummary': $7.SessionSummary$json,
  '.dekki.card.v1.ListHandsRequest': $7.ListHandsRequest$json,
  '.dekki.card.v1.ListHandsResponse': $7.ListHandsResponse$json,
  '.dekki.card.v1.GetHandRequest': $7.GetHandRequest$json,
  '.dekki.card.v1.GetHandResponse': $7.GetHandResponse$json,
  '.dekki.card.v1.ListChipEntriesRequest': $7.ListChipEntriesRequest$json,
  '.dekki.card.v1.ListChipEntriesResponse': $7.ListChipEntriesResponse$json,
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
    'kuY2FyZC52MS5SZWFkRXZlbnRzUmVzcG9uc2USXQoOTGlzdE15U2Vzc2lvbnMSJC5kZWtraS5j'
    'YXJkLnYxLkxpc3RNeVNlc3Npb25zUmVxdWVzdBolLmRla2tpLmNhcmQudjEuTGlzdE15U2Vzc2'
    'lvbnNSZXNwb25zZRJOCglMaXN0SGFuZHMSHy5kZWtraS5jYXJkLnYxLkxpc3RIYW5kc1JlcXVl'
    'c3QaIC5kZWtraS5jYXJkLnYxLkxpc3RIYW5kc1Jlc3BvbnNlEkgKB0dldEhhbmQSHS5kZWtraS'
    '5jYXJkLnYxLkdldEhhbmRSZXF1ZXN0Gh4uZGVra2kuY2FyZC52MS5HZXRIYW5kUmVzcG9uc2US'
    'YAoPTGlzdENoaXBFbnRyaWVzEiUuZGVra2kuY2FyZC52MS5MaXN0Q2hpcEVudHJpZXNSZXF1ZX'
    'N0GiYuZGVra2kuY2FyZC52MS5MaXN0Q2hpcEVudHJpZXNSZXNwb25zZQ==');
