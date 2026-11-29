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

import 'commands.pb.dart' as $6;
import 'history.pb.dart' as $7;
import 'table.pb.dart' as $5;

class CardTableServiceApi {
  $pb.RpcClient _client;
  CardTableServiceApi(this._client);

  $async.Future<$5.CreateSessionResponse> createSession(
          $pb.ClientContext? ctx, $5.CreateSessionRequest request) =>
      _client.invoke<$5.CreateSessionResponse>(ctx, 'CardTableService',
          'CreateSession', request, $5.CreateSessionResponse());
  $async.Future<$5.ResolveInviteResponse> resolveInvite(
          $pb.ClientContext? ctx, $5.ResolveInviteRequest request) =>
      _client.invoke<$5.ResolveInviteResponse>(ctx, 'CardTableService',
          'ResolveInvite', request, $5.ResolveInviteResponse());
  $async.Future<$5.JoinSessionResponse> joinSession(
          $pb.ClientContext? ctx, $5.JoinSessionRequest request) =>
      _client.invoke<$5.JoinSessionResponse>(ctx, 'CardTableService',
          'JoinSession', request, $5.JoinSessionResponse());
  $async.Future<$5.GetRuleCatalogResponse> getRuleCatalog(
          $pb.ClientContext? ctx, $5.GetRuleCatalogRequest request) =>
      _client.invoke<$5.GetRuleCatalogResponse>(ctx, 'CardTableService',
          'GetRuleCatalog', request, $5.GetRuleCatalogResponse());
  $async.Future<$5.GetSessionResponse> getSession(
          $pb.ClientContext? ctx, $5.GetSessionRequest request) =>
      _client.invoke<$5.GetSessionResponse>(ctx, 'CardTableService',
          'GetSession', request, $5.GetSessionResponse());
  $async.Future<$6.ApplyCommandResponse> applyCommand(
          $pb.ClientContext? ctx, $6.ApplyCommandRequest request) =>
      _client.invoke<$6.ApplyCommandResponse>(ctx, 'CardTableService',
          'ApplyCommand', request, $6.ApplyCommandResponse());
  $async.Future<$7.ReadEventsResponse> readEvents(
          $pb.ClientContext? ctx, $7.ReadEventsRequest request) =>
      _client.invoke<$7.ReadEventsResponse>(ctx, 'CardTableService',
          'ReadEvents', request, $7.ReadEventsResponse());
  $async.Future<$7.ListMySessionsResponse> listMySessions(
          $pb.ClientContext? ctx, $7.ListMySessionsRequest request) =>
      _client.invoke<$7.ListMySessionsResponse>(ctx, 'CardTableService',
          'ListMySessions', request, $7.ListMySessionsResponse());
  $async.Future<$7.ListHandsResponse> listHands(
          $pb.ClientContext? ctx, $7.ListHandsRequest request) =>
      _client.invoke<$7.ListHandsResponse>(ctx, 'CardTableService', 'ListHands',
          request, $7.ListHandsResponse());
  $async.Future<$7.GetHandResponse> getHand(
          $pb.ClientContext? ctx, $7.GetHandRequest request) =>
      _client.invoke<$7.GetHandResponse>(
          ctx, 'CardTableService', 'GetHand', request, $7.GetHandResponse());
  $async.Future<$7.ListChipEntriesResponse> listChipEntries(
          $pb.ClientContext? ctx, $7.ListChipEntriesRequest request) =>
      _client.invoke<$7.ListChipEntriesResponse>(ctx, 'CardTableService',
          'ListChipEntries', request, $7.ListChipEntriesResponse());
}
