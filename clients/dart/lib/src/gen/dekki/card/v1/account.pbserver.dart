//
//  Generated code. Do not modify.
//  source: dekki/card/v1/account.proto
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

import 'account.pb.dart' as $0;
import 'account.pbjson.dart';

export 'account.pb.dart';

abstract class AccountLinkServiceBase extends $pb.GeneratedService {
  $async.Future<$0.BeginAccountLinkResponse> beginAccountLink(
      $pb.ServerContext ctx, $0.BeginAccountLinkRequest request);
  $async.Future<$0.ResolveAccountLinkConflictResponse>
      resolveAccountLinkConflict(
          $pb.ServerContext ctx, $0.ResolveAccountLinkConflictRequest request);
  $async.Future<$0.GetAccountLinkStatusResponse> getAccountLinkStatus(
      $pb.ServerContext ctx, $0.GetAccountLinkStatusRequest request);

  $pb.GeneratedMessage createRequest($core.String methodName) {
    switch (methodName) {
      case 'BeginAccountLink':
        return $0.BeginAccountLinkRequest();
      case 'ResolveAccountLinkConflict':
        return $0.ResolveAccountLinkConflictRequest();
      case 'GetAccountLinkStatus':
        return $0.GetAccountLinkStatusRequest();
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $async.Future<$pb.GeneratedMessage> handleCall($pb.ServerContext ctx,
      $core.String methodName, $pb.GeneratedMessage request) {
    switch (methodName) {
      case 'BeginAccountLink':
        return this
            .beginAccountLink(ctx, request as $0.BeginAccountLinkRequest);
      case 'ResolveAccountLinkConflict':
        return this.resolveAccountLinkConflict(
            ctx, request as $0.ResolveAccountLinkConflictRequest);
      case 'GetAccountLinkStatus':
        return this.getAccountLinkStatus(
            ctx, request as $0.GetAccountLinkStatusRequest);
      default:
        throw $core.ArgumentError('Unknown method: $methodName');
    }
  }

  $core.Map<$core.String, $core.dynamic> get $json =>
      AccountLinkServiceBase$json;
  $core.Map<$core.String, $core.Map<$core.String, $core.dynamic>>
      get $messageJson => AccountLinkServiceBase$messageJson;
}
