//
//  Generated code. Do not modify.
//  source: dekki/card/v1/service.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:async' as $async;
import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

import 'commands.pb.dart' as $7;
import 'history.pb.dart' as $8;
import 'table.pb.dart' as $6;

class CardTableServiceApi {
  $pb.RpcClient _client;
  CardTableServiceApi(this._client);

  $async.Future<$6.CreateSessionResponse> createSession(
          $pb.ClientContext? ctx, $6.CreateSessionRequest request) =>
      _client.invoke<$6.CreateSessionResponse>(ctx, 'CardTableService',
          'CreateSession', request, $6.CreateSessionResponse());
  $async.Future<$6.ResolveInviteResponse> resolveInvite(
          $pb.ClientContext? ctx, $6.ResolveInviteRequest request) =>
      _client.invoke<$6.ResolveInviteResponse>(ctx, 'CardTableService',
          'ResolveInvite', request, $6.ResolveInviteResponse());
  $async.Future<$6.JoinSessionResponse> joinSession(
          $pb.ClientContext? ctx, $6.JoinSessionRequest request) =>
      _client.invoke<$6.JoinSessionResponse>(ctx, 'CardTableService',
          'JoinSession', request, $6.JoinSessionResponse());
  $async.Future<$6.GetRuleCatalogResponse> getRuleCatalog(
          $pb.ClientContext? ctx, $6.GetRuleCatalogRequest request) =>
      _client.invoke<$6.GetRuleCatalogResponse>(ctx, 'CardTableService',
          'GetRuleCatalog', request, $6.GetRuleCatalogResponse());
  $async.Future<$6.GetSessionResponse> getSession(
          $pb.ClientContext? ctx, $6.GetSessionRequest request) =>
      _client.invoke<$6.GetSessionResponse>(ctx, 'CardTableService',
          'GetSession', request, $6.GetSessionResponse());
  $async.Future<$7.ApplyCommandResponse> applyCommand(
          $pb.ClientContext? ctx, $7.ApplyCommandRequest request) =>
      _client.invoke<$7.ApplyCommandResponse>(ctx, 'CardTableService',
          'ApplyCommand', request, $7.ApplyCommandResponse());
  $async.Future<$8.ReadEventsResponse> readEvents(
          $pb.ClientContext? ctx, $8.ReadEventsRequest request) =>
      _client.invoke<$8.ReadEventsResponse>(ctx, 'CardTableService',
          'ReadEvents', request, $8.ReadEventsResponse());
  $async.Future<$6.ReportNameResponse> reportName(
          $pb.ClientContext? ctx, $6.ReportNameRequest request) =>
      _client.invoke<$6.ReportNameResponse>(ctx, 'CardTableService',
          'ReportName', request, $6.ReportNameResponse());
  $async.Future<$6.BlockMemberResponse> blockMember(
          $pb.ClientContext? ctx, $6.BlockMemberRequest request) =>
      _client.invoke<$6.BlockMemberResponse>(ctx, 'CardTableService',
          'BlockMember', request, $6.BlockMemberResponse());
  $async.Future<$6.UnblockMemberResponse> unblockMember(
          $pb.ClientContext? ctx, $6.UnblockMemberRequest request) =>
      _client.invoke<$6.UnblockMemberResponse>(ctx, 'CardTableService',
          'UnblockMember', request, $6.UnblockMemberResponse());
  $async.Future<$8.ListMySessionsResponse> listMySessions(
          $pb.ClientContext? ctx, $8.ListMySessionsRequest request) =>
      _client.invoke<$8.ListMySessionsResponse>(ctx, 'CardTableService',
          'ListMySessions', request, $8.ListMySessionsResponse());
  $async.Future<$8.ListHandsResponse> listHands(
          $pb.ClientContext? ctx, $8.ListHandsRequest request) =>
      _client.invoke<$8.ListHandsResponse>(ctx, 'CardTableService', 'ListHands',
          request, $8.ListHandsResponse());
  $async.Future<$8.GetHandResponse> getHand(
          $pb.ClientContext? ctx, $8.GetHandRequest request) =>
      _client.invoke<$8.GetHandResponse>(
          ctx, 'CardTableService', 'GetHand', request, $8.GetHandResponse());
  $async.Future<$8.ListChipEntriesResponse> listChipEntries(
          $pb.ClientContext? ctx, $8.ListChipEntriesRequest request) =>
      _client.invoke<$8.ListChipEntriesResponse>(ctx, 'CardTableService',
          'ListChipEntries', request, $8.ListChipEntriesResponse());
}
