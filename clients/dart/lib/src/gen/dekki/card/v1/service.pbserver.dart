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

import 'commands.pb.dart' as $7;
import 'history.pb.dart' as $8;
import 'service.pbjson.dart';
import 'table.pb.dart' as $6;

export 'service.pb.dart';

abstract class CardTableServiceBase extends $pb.GeneratedService {
  $async.Future<$6.CreateSessionResponse> createSession(
      $pb.ServerContext ctx, $6.CreateSessionRequest request);
  $async.Future<$6.ResolveInviteResponse> resolveInvite(
      $pb.ServerContext ctx, $6.ResolveInviteRequest request);
  $async.Future<$6.JoinSessionResponse> joinSession(
      $pb.ServerContext ctx, $6.JoinSessionRequest request);
  $async.Future<$6.GetRuleCatalogResponse> getRuleCatalog(
      $pb.ServerContext ctx, $6.GetRuleCatalogRequest request);
  $async.Future<$6.GetSessionResponse> getSession(
      $pb.ServerContext ctx, $6.GetSessionRequest request);
  $async.Future<$7.ApplyCommandResponse> applyCommand(
      $pb.ServerContext ctx, $7.ApplyCommandRequest request);
  $async.Future<$8.ReadEventsResponse> readEvents(
      $pb.ServerContext ctx, $8.ReadEventsRequest request);
  $async.Future<$6.ReportNameResponse> reportName(
      $pb.ServerContext ctx, $6.ReportNameRequest request);
  $async.Future<$6.BlockMemberResponse> blockMember(
      $pb.ServerContext ctx, $6.BlockMemberRequest request);
  $async.Future<$6.UnblockMemberResponse> unblockMember(
      $pb.ServerContext ctx, $6.UnblockMemberRequest request);
  $async.Future<$8.ListMySessionsResponse> listMySessions(
      $pb.ServerContext ctx, $8.ListMySessionsRequest request);
  $async.Future<$8.ListHandsResponse> listHands(
      $pb.ServerContext ctx, $8.ListHandsRequest request);
  $async.Future<$8.GetHandResponse> getHand(
      $pb.ServerContext ctx, $8.GetHandRequest request);
  $async.Future<$8.ListChipEntriesResponse> listChipEntries(
      $pb.ServerContext ctx, $8.ListChipEntriesRequest request);

  $pb.GeneratedMessage createRequest($core.String methodName) {
    switch (methodName) {
      case 'CreateSession':
        return $6.CreateSessionRequest();
      case 'ResolveInvite':
        return $6.ResolveInviteRequest();
      case 'JoinSession':
        return $6.JoinSessionRequest();
      case 'GetRuleCatalog':
        return $6.GetRuleCatalogRequest();
      case 'GetSession':
        return $6.GetSessionRequest();
      case 'ApplyCommand':
        return $7.ApplyCommandRequest();
      case 'ReadEvents':
        return $8.ReadEventsRequest();
      case 'ReportName':
        return $6.ReportNameRequest();
      case 'BlockMember':
        return $6.BlockMemberRequest();
      case 'UnblockMember':
        return $6.UnblockMemberRequest();
      case 'ListMySessions':
        return $8.ListMySessionsRequest();
      case 'ListHands':
        return $8.ListHandsRequest();
      case 'GetHand':
        return $8.GetHandRequest();
      case 'ListChipEntries':
        return $8.ListChipEntriesRequest();
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $async.Future<$pb.GeneratedMessage> handleCall($pb.ServerContext ctx,
      $core.String methodName, $pb.GeneratedMessage request) {
    switch (methodName) {
      case 'CreateSession':
        return this.createSession(ctx, request as $6.CreateSessionRequest);
      case 'ResolveInvite':
        return this.resolveInvite(ctx, request as $6.ResolveInviteRequest);
      case 'JoinSession':
        return this.joinSession(ctx, request as $6.JoinSessionRequest);
      case 'GetRuleCatalog':
        return this.getRuleCatalog(ctx, request as $6.GetRuleCatalogRequest);
      case 'GetSession':
        return this.getSession(ctx, request as $6.GetSessionRequest);
      case 'ApplyCommand':
        return this.applyCommand(ctx, request as $7.ApplyCommandRequest);
      case 'ReadEvents':
        return this.readEvents(ctx, request as $8.ReadEventsRequest);
      case 'ReportName':
        return this.reportName(ctx, request as $6.ReportNameRequest);
      case 'BlockMember':
        return this.blockMember(ctx, request as $6.BlockMemberRequest);
      case 'UnblockMember':
        return this.unblockMember(ctx, request as $6.UnblockMemberRequest);
      case 'ListMySessions':
        return this.listMySessions(ctx, request as $8.ListMySessionsRequest);
      case 'ListHands':
        return this.listHands(ctx, request as $8.ListHandsRequest);
      case 'GetHand':
        return this.getHand(ctx, request as $8.GetHandRequest);
      case 'ListChipEntries':
        return this.listChipEntries(ctx, request as $8.ListChipEntriesRequest);
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $core.Map<$core.String, $core.dynamic> get $json => CardTableServiceBase$json;
  $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
      get $messageJson => CardTableServiceBase$messageJson;
}
