//
//  Generated code. Do not modify.
//  source: dekki/card/v1/service.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names
// ignore_for_file: deprecated_member_use_from_same_package, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:async' as $async;
import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

import 'commands.pb.dart' as $6;
import 'history.pb.dart' as $7;
import 'service.pbjson.dart';
import 'table.pb.dart' as $5;

export 'service.pb.dart';

abstract class CardTableServiceBase extends $pb.GeneratedService {
  $async.Future<$5.CreateSessionResponse> createSession(
      $pb.ServerContext ctx, $5.CreateSessionRequest request);
  $async.Future<$5.ResolveInviteResponse> resolveInvite(
      $pb.ServerContext ctx, $5.ResolveInviteRequest request);
  $async.Future<$5.JoinSessionResponse> joinSession(
      $pb.ServerContext ctx, $5.JoinSessionRequest request);
  $async.Future<$5.GetRuleCatalogResponse> getRuleCatalog(
      $pb.ServerContext ctx, $5.GetRuleCatalogRequest request);
  $async.Future<$5.GetSessionResponse> getSession(
      $pb.ServerContext ctx, $5.GetSessionRequest request);
  $async.Future<$6.ApplyCommandResponse> applyCommand(
      $pb.ServerContext ctx, $6.ApplyCommandRequest request);
  $async.Future<$7.ReadEventsResponse> readEvents(
      $pb.ServerContext ctx, $7.ReadEventsRequest request);
  $async.Future<$7.ListMySessionsResponse> listMySessions(
      $pb.ServerContext ctx, $7.ListMySessionsRequest request);
  $async.Future<$7.ListHandsResponse> listHands(
      $pb.ServerContext ctx, $7.ListHandsRequest request);
  $async.Future<$7.GetHandResponse> getHand(
      $pb.ServerContext ctx, $7.GetHandRequest request);
  $async.Future<$7.ListChipEntriesResponse> listChipEntries(
      $pb.ServerContext ctx, $7.ListChipEntriesRequest request);

  $pb.GeneratedMessage createRequest($core.String methodName) {
    switch (methodName) {
      case 'CreateSession':
        return $5.CreateSessionRequest();
      case 'ResolveInvite':
        return $5.ResolveInviteRequest();
      case 'JoinSession':
        return $5.JoinSessionRequest();
      case 'GetRuleCatalog':
        return $5.GetRuleCatalogRequest();
      case 'GetSession':
        return $5.GetSessionRequest();
      case 'ApplyCommand':
        return $6.ApplyCommandRequest();
      case 'ReadEvents':
        return $7.ReadEventsRequest();
      case 'ListMySessions':
        return $7.ListMySessionsRequest();
      case 'ListHands':
        return $7.ListHandsRequest();
      case 'GetHand':
        return $7.GetHandRequest();
      case 'ListChipEntries':
        return $7.ListChipEntriesRequest();
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $async.Future<$pb.GeneratedMessage> handleCall($pb.ServerContext ctx,
      $core.String methodName, $pb.GeneratedMessage request) {
    switch (methodName) {
      case 'CreateSession':
        return this.createSession(ctx, request as $5.CreateSessionRequest);
      case 'ResolveInvite':
        return this.resolveInvite(ctx, request as $5.ResolveInviteRequest);
      case 'JoinSession':
        return this.joinSession(ctx, request as $5.JoinSessionRequest);
      case 'GetRuleCatalog':
        return this.getRuleCatalog(ctx, request as $5.GetRuleCatalogRequest);
      case 'GetSession':
        return this.getSession(ctx, request as $5.GetSessionRequest);
      case 'ApplyCommand':
        return this.applyCommand(ctx, request as $6.ApplyCommandRequest);
      case 'ReadEvents':
        return this.readEvents(ctx, request as $7.ReadEventsRequest);
      case 'ListMySessions':
        return this.listMySessions(ctx, request as $7.ListMySessionsRequest);
      case 'ListHands':
        return this.listHands(ctx, request as $7.ListHandsRequest);
      case 'GetHand':
        return this.getHand(ctx, request as $7.GetHandRequest);
      case 'ListChipEntries':
        return this.listChipEntries(ctx, request as $7.ListChipEntriesRequest);
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $core.Map<$core.String, $core.dynamic> get $json => CardTableServiceBase$json;
  $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
      get $messageJson => CardTableServiceBase$messageJson;
}
