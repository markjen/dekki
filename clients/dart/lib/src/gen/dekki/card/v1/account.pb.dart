//
//  Generated code. Do not modify.
//  source: dekki/card/v1/account.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:async' as $async;
import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

import 'account.pbenum.dart';

export 'account.pbenum.dart';

/// Request to delete the authenticated caller's account.
class DeleteAccountRequest extends $pb.GeneratedMessage {
  factory DeleteAccountRequest({
    $core.String? requestId,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    return $result;
  }
  DeleteAccountRequest._() : super();
  factory DeleteAccountRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory DeleteAccountRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'DeleteAccountRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  DeleteAccountRequest clone() =>
      DeleteAccountRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  DeleteAccountRequest copyWith(void Function(DeleteAccountRequest) updates) =>
      super.copyWith((message) => updates(message as DeleteAccountRequest))
          as DeleteAccountRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static DeleteAccountRequest create() => DeleteAccountRequest._();
  DeleteAccountRequest createEmptyInstance() => create();
  static $pb.PbList<DeleteAccountRequest> createRepeated() =>
      $pb.PbList<DeleteAccountRequest>();
  @$core.pragma('dart2js:noInline')
  static DeleteAccountRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<DeleteAccountRequest>(create);
  static DeleteAccountRequest? _defaultInstance;

  /// Scoped to the authenticated principal. An exact retry returns the
  /// recorded status instead of starting a second deletion.
  @$pb.TagNumber(1)
  $core.String get requestId => $_getSZ(0);
  @$pb.TagNumber(1)
  set requestId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRequestId() => $_has(0);
  @$pb.TagNumber(1)
  void clearRequestId() => clearField(1);
}

/// Result of starting or replaying a deletion request.
class DeleteAccountResponse extends $pb.GeneratedMessage {
  factory DeleteAccountResponse({
    AccountDeletionStatus? status,
  }) {
    final $result = create();
    if (status != null) {
      $result.status = status;
    }
    return $result;
  }
  DeleteAccountResponse._() : super();
  factory DeleteAccountResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory DeleteAccountResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'DeleteAccountResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<AccountDeletionStatus>(1, _omitFieldNames ? '' : 'status',
        subBuilder: AccountDeletionStatus.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  DeleteAccountResponse clone() =>
      DeleteAccountResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  DeleteAccountResponse copyWith(
          void Function(DeleteAccountResponse) updates) =>
      super.copyWith((message) => updates(message as DeleteAccountResponse))
          as DeleteAccountResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static DeleteAccountResponse create() => DeleteAccountResponse._();
  DeleteAccountResponse createEmptyInstance() => create();
  static $pb.PbList<DeleteAccountResponse> createRepeated() =>
      $pb.PbList<DeleteAccountResponse>();
  @$core.pragma('dart2js:noInline')
  static DeleteAccountResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<DeleteAccountResponse>(create);
  static DeleteAccountResponse? _defaultInstance;

  /// Current deletion status for this principal.
  @$pb.TagNumber(1)
  AccountDeletionStatus get status => $_getN(0);
  @$pb.TagNumber(1)
  set status(AccountDeletionStatus v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStatus() => $_has(0);
  @$pb.TagNumber(1)
  void clearStatus() => clearField(1);
  @$pb.TagNumber(1)
  AccountDeletionStatus ensureStatus() => $_ensure(0);
}

/// Read deletion status using the caller's authenticated identity.
class GetAccountDeletionStatusRequest extends $pb.GeneratedMessage {
  factory GetAccountDeletionStatusRequest() => create();
  GetAccountDeletionStatusRequest._() : super();
  factory GetAccountDeletionStatusRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetAccountDeletionStatusRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetAccountDeletionStatusRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetAccountDeletionStatusRequest clone() =>
      GetAccountDeletionStatusRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetAccountDeletionStatusRequest copyWith(
          void Function(GetAccountDeletionStatusRequest) updates) =>
      super.copyWith(
              (message) => updates(message as GetAccountDeletionStatusRequest))
          as GetAccountDeletionStatusRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetAccountDeletionStatusRequest create() =>
      GetAccountDeletionStatusRequest._();
  GetAccountDeletionStatusRequest createEmptyInstance() => create();
  static $pb.PbList<GetAccountDeletionStatusRequest> createRepeated() =>
      $pb.PbList<GetAccountDeletionStatusRequest>();
  @$core.pragma('dart2js:noInline')
  static GetAccountDeletionStatusRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetAccountDeletionStatusRequest>(
          create);
  static GetAccountDeletionStatusRequest? _defaultInstance;
}

/// The deletion state visible to the authenticated caller.
class GetAccountDeletionStatusResponse extends $pb.GeneratedMessage {
  factory GetAccountDeletionStatusResponse({
    AccountDeletionStatus? status,
  }) {
    final $result = create();
    if (status != null) {
      $result.status = status;
    }
    return $result;
  }
  GetAccountDeletionStatusResponse._() : super();
  factory GetAccountDeletionStatusResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetAccountDeletionStatusResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetAccountDeletionStatusResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<AccountDeletionStatus>(1, _omitFieldNames ? '' : 'status',
        subBuilder: AccountDeletionStatus.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetAccountDeletionStatusResponse clone() =>
      GetAccountDeletionStatusResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetAccountDeletionStatusResponse copyWith(
          void Function(GetAccountDeletionStatusResponse) updates) =>
      super.copyWith(
              (message) => updates(message as GetAccountDeletionStatusResponse))
          as GetAccountDeletionStatusResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetAccountDeletionStatusResponse create() =>
      GetAccountDeletionStatusResponse._();
  GetAccountDeletionStatusResponse createEmptyInstance() => create();
  static $pb.PbList<GetAccountDeletionStatusResponse> createRepeated() =>
      $pb.PbList<GetAccountDeletionStatusResponse>();
  @$core.pragma('dart2js:noInline')
  static GetAccountDeletionStatusResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetAccountDeletionStatusResponse>(
          create);
  static GetAccountDeletionStatusResponse? _defaultInstance;

  /// Current deletion status, including when no request exists.
  @$pb.TagNumber(1)
  AccountDeletionStatus get status => $_getN(0);
  @$pb.TagNumber(1)
  set status(AccountDeletionStatus v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStatus() => $_has(0);
  @$pb.TagNumber(1)
  void clearStatus() => clearField(1);
  @$pb.TagNumber(1)
  AccountDeletionStatus ensureStatus() => $_ensure(0);
}

/// Progress of an account deletion across the caller's tables.
class AccountDeletionStatus extends $pb.GeneratedMessage {
  factory AccountDeletionStatus({
    $core.String? requestId,
    AccountDeletionPhase? phase,
    $core.int? retiredTables,
    $core.int? pendingTables,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (phase != null) {
      $result.phase = phase;
    }
    if (retiredTables != null) {
      $result.retiredTables = retiredTables;
    }
    if (pendingTables != null) {
      $result.pendingTables = pendingTables;
    }
    return $result;
  }
  AccountDeletionStatus._() : super();
  factory AccountDeletionStatus.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory AccountDeletionStatus.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'AccountDeletionStatus',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..e<AccountDeletionPhase>(
        2, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: AccountDeletionPhase.ACCOUNT_DELETION_PHASE_UNSPECIFIED,
        valueOf: AccountDeletionPhase.valueOf,
        enumValues: AccountDeletionPhase.values)
    ..a<$core.int>(
        3, _omitFieldNames ? '' : 'retiredTables', $pb.PbFieldType.OU3)
    ..a<$core.int>(
        4, _omitFieldNames ? '' : 'pendingTables', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  AccountDeletionStatus clone() =>
      AccountDeletionStatus()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  AccountDeletionStatus copyWith(
          void Function(AccountDeletionStatus) updates) =>
      super.copyWith((message) => updates(message as AccountDeletionStatus))
          as AccountDeletionStatus;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static AccountDeletionStatus create() => AccountDeletionStatus._();
  AccountDeletionStatus createEmptyInstance() => create();
  static $pb.PbList<AccountDeletionStatus> createRepeated() =>
      $pb.PbList<AccountDeletionStatus>();
  @$core.pragma('dart2js:noInline')
  static AccountDeletionStatus getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<AccountDeletionStatus>(create);
  static AccountDeletionStatus? _defaultInstance;

  /// The request that started this deletion, empty when no deletion was
  /// ever requested for this principal.
  @$pb.TagNumber(1)
  $core.String get requestId => $_getSZ(0);
  @$pb.TagNumber(1)
  set requestId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRequestId() => $_has(0);
  @$pb.TagNumber(1)
  void clearRequestId() => clearField(1);

  /// The stage the deletion has reached.
  @$pb.TagNumber(2)
  AccountDeletionPhase get phase => $_getN(1);
  @$pb.TagNumber(2)
  set phase(AccountDeletionPhase v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPhase() => $_has(1);
  @$pb.TagNumber(2)
  void clearPhase() => clearField(2);

  /// Number of the caller's tables whose retirement has committed.
  @$pb.TagNumber(3)
  $core.int get retiredTables => $_getIZ(2);
  @$pb.TagNumber(3)
  set retiredTables($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasRetiredTables() => $_has(2);
  @$pb.TagNumber(3)
  void clearRetiredTables() => clearField(3);

  /// Number of the caller's tables still waiting for retirement.
  @$pb.TagNumber(4)
  $core.int get pendingTables => $_getIZ(3);
  @$pb.TagNumber(4)
  set pendingTables($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPendingTables() => $_has(3);
  @$pb.TagNumber(4)
  void clearPendingTables() => clearField(4);
}

/// Request to link the authenticated guest to a verified identity.
class BeginAccountLinkRequest extends $pb.GeneratedMessage {
  factory BeginAccountLinkRequest({
    $core.String? requestId,
    $core.String? targetIdentityToken,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (targetIdentityToken != null) {
      $result.targetIdentityToken = targetIdentityToken;
    }
    return $result;
  }
  BeginAccountLinkRequest._() : super();
  factory BeginAccountLinkRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BeginAccountLinkRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BeginAccountLinkRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'targetIdentityToken')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BeginAccountLinkRequest clone() =>
      BeginAccountLinkRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BeginAccountLinkRequest copyWith(
          void Function(BeginAccountLinkRequest) updates) =>
      super.copyWith((message) => updates(message as BeginAccountLinkRequest))
          as BeginAccountLinkRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BeginAccountLinkRequest create() => BeginAccountLinkRequest._();
  BeginAccountLinkRequest createEmptyInstance() => create();
  static $pb.PbList<BeginAccountLinkRequest> createRepeated() =>
      $pb.PbList<BeginAccountLinkRequest>();
  @$core.pragma('dart2js:noInline')
  static BeginAccountLinkRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BeginAccountLinkRequest>(create);
  static BeginAccountLinkRequest? _defaultInstance;

  /// Scoped to the authenticated guest. An exact retry returns the same link.
  @$pb.TagNumber(1)
  $core.String get requestId => $_getSZ(0);
  @$pb.TagNumber(1)
  set requestId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRequestId() => $_has(0);
  @$pb.TagNumber(1)
  void clearRequestId() => clearField(1);

  /// A short-lived identity-provider token proving control of the target
  /// credential. The normal bearer credential must independently authenticate
  /// the guest. Never log either token or persist it in link records.
  @$pb.TagNumber(2)
  $core.String get targetIdentityToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set targetIdentityToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasTargetIdentityToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearTargetIdentityToken() => clearField(2);
}

/// Current state of a newly started or replayed account link.
class BeginAccountLinkResponse extends $pb.GeneratedMessage {
  factory BeginAccountLinkResponse({
    AccountLinkStatus? status,
  }) {
    final $result = create();
    if (status != null) {
      $result.status = status;
    }
    return $result;
  }
  BeginAccountLinkResponse._() : super();
  factory BeginAccountLinkResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BeginAccountLinkResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BeginAccountLinkResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<AccountLinkStatus>(1, _omitFieldNames ? '' : 'status',
        subBuilder: AccountLinkStatus.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BeginAccountLinkResponse clone() =>
      BeginAccountLinkResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BeginAccountLinkResponse copyWith(
          void Function(BeginAccountLinkResponse) updates) =>
      super.copyWith((message) => updates(message as BeginAccountLinkResponse))
          as BeginAccountLinkResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BeginAccountLinkResponse create() => BeginAccountLinkResponse._();
  BeginAccountLinkResponse createEmptyInstance() => create();
  static $pb.PbList<BeginAccountLinkResponse> createRepeated() =>
      $pb.PbList<BeginAccountLinkResponse>();
  @$core.pragma('dart2js:noInline')
  static BeginAccountLinkResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BeginAccountLinkResponse>(create);
  static BeginAccountLinkResponse? _defaultInstance;

  /// The link and any unresolved table conflicts.
  @$pb.TagNumber(1)
  AccountLinkStatus get status => $_getN(0);
  @$pb.TagNumber(1)
  set status(AccountLinkStatus v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStatus() => $_has(0);
  @$pb.TagNumber(1)
  void clearStatus() => clearField(1);
  @$pb.TagNumber(1)
  AccountLinkStatus ensureStatus() => $_ensure(0);
}

/// Choice of membership to keep for one conflicting table.
class ResolveAccountLinkConflictRequest extends $pb.GeneratedMessage {
  factory ResolveAccountLinkConflictRequest({
    $core.String? linkId,
    $core.String? requestId,
    $core.String? sessionId,
    $core.String? expectedGuestMemberId,
    $core.String? expectedAccountMemberId,
    KeepAccountLinkMembership? keep,
  }) {
    final $result = create();
    if (linkId != null) {
      $result.linkId = linkId;
    }
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (expectedGuestMemberId != null) {
      $result.expectedGuestMemberId = expectedGuestMemberId;
    }
    if (expectedAccountMemberId != null) {
      $result.expectedAccountMemberId = expectedAccountMemberId;
    }
    if (keep != null) {
      $result.keep = keep;
    }
    return $result;
  }
  ResolveAccountLinkConflictRequest._() : super();
  factory ResolveAccountLinkConflictRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ResolveAccountLinkConflictRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ResolveAccountLinkConflictRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'linkId')
    ..aOS(2, _omitFieldNames ? '' : 'requestId')
    ..aOS(3, _omitFieldNames ? '' : 'sessionId')
    ..aOS(4, _omitFieldNames ? '' : 'expectedGuestMemberId')
    ..aOS(5, _omitFieldNames ? '' : 'expectedAccountMemberId')
    ..e<KeepAccountLinkMembership>(
        6, _omitFieldNames ? '' : 'keep', $pb.PbFieldType.OE,
        defaultOrMaker:
            KeepAccountLinkMembership.KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED,
        valueOf: KeepAccountLinkMembership.valueOf,
        enumValues: KeepAccountLinkMembership.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ResolveAccountLinkConflictRequest clone() =>
      ResolveAccountLinkConflictRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ResolveAccountLinkConflictRequest copyWith(
          void Function(ResolveAccountLinkConflictRequest) updates) =>
      super.copyWith((message) =>
              updates(message as ResolveAccountLinkConflictRequest))
          as ResolveAccountLinkConflictRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ResolveAccountLinkConflictRequest create() =>
      ResolveAccountLinkConflictRequest._();
  ResolveAccountLinkConflictRequest createEmptyInstance() => create();
  static $pb.PbList<ResolveAccountLinkConflictRequest> createRepeated() =>
      $pb.PbList<ResolveAccountLinkConflictRequest>();
  @$core.pragma('dart2js:noInline')
  static ResolveAccountLinkConflictRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ResolveAccountLinkConflictRequest>(
          create);
  static ResolveAccountLinkConflictRequest? _defaultInstance;

  /// The account link that owns the conflict.
  @$pb.TagNumber(1)
  $core.String get linkId => $_getSZ(0);
  @$pb.TagNumber(1)
  set linkId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasLinkId() => $_has(0);
  @$pb.TagNumber(1)
  void clearLinkId() => clearField(1);

  /// Scoped to the authenticated principal and the link.
  @$pb.TagNumber(2)
  $core.String get requestId => $_getSZ(1);
  @$pb.TagNumber(2)
  set requestId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasRequestId() => $_has(1);
  @$pb.TagNumber(2)
  void clearRequestId() => clearField(2);

  /// The table whose two memberships are in conflict.
  @$pb.TagNumber(3)
  $core.String get sessionId => $_getSZ(2);
  @$pb.TagNumber(3)
  set sessionId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasSessionId() => $_has(2);
  @$pb.TagNumber(3)
  void clearSessionId() => clearField(3);

  /// Both IDs must still match the conflict at commit time. If the pair has
  /// changed, return the new conflict and require a new explicit choice.
  @$pb.TagNumber(4)
  $core.String get expectedGuestMemberId => $_getSZ(3);
  @$pb.TagNumber(4)
  set expectedGuestMemberId($core.String v) {
    $_setString(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasExpectedGuestMemberId() => $_has(3);
  @$pb.TagNumber(4)
  void clearExpectedGuestMemberId() => clearField(4);

  /// The existing account member ID shown when the caller made the choice.
  @$pb.TagNumber(5)
  $core.String get expectedAccountMemberId => $_getSZ(4);
  @$pb.TagNumber(5)
  set expectedAccountMemberId($core.String v) {
    $_setString(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasExpectedAccountMemberId() => $_has(4);
  @$pb.TagNumber(5)
  void clearExpectedAccountMemberId() => clearField(5);

  /// The membership the caller explicitly chose to keep.
  @$pb.TagNumber(6)
  KeepAccountLinkMembership get keep => $_getN(5);
  @$pb.TagNumber(6)
  set keep(KeepAccountLinkMembership v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasKeep() => $_has(5);
  @$pb.TagNumber(6)
  void clearKeep() => clearField(6);
}

/// Link status after attempting to resolve one membership conflict.
class ResolveAccountLinkConflictResponse extends $pb.GeneratedMessage {
  factory ResolveAccountLinkConflictResponse({
    AccountLinkStatus? status,
  }) {
    final $result = create();
    if (status != null) {
      $result.status = status;
    }
    return $result;
  }
  ResolveAccountLinkConflictResponse._() : super();
  factory ResolveAccountLinkConflictResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ResolveAccountLinkConflictResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ResolveAccountLinkConflictResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<AccountLinkStatus>(1, _omitFieldNames ? '' : 'status',
        subBuilder: AccountLinkStatus.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ResolveAccountLinkConflictResponse clone() =>
      ResolveAccountLinkConflictResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ResolveAccountLinkConflictResponse copyWith(
          void Function(ResolveAccountLinkConflictResponse) updates) =>
      super.copyWith((message) =>
              updates(message as ResolveAccountLinkConflictResponse))
          as ResolveAccountLinkConflictResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ResolveAccountLinkConflictResponse create() =>
      ResolveAccountLinkConflictResponse._();
  ResolveAccountLinkConflictResponse createEmptyInstance() => create();
  static $pb.PbList<ResolveAccountLinkConflictResponse> createRepeated() =>
      $pb.PbList<ResolveAccountLinkConflictResponse>();
  @$core.pragma('dart2js:noInline')
  static ResolveAccountLinkConflictResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ResolveAccountLinkConflictResponse>(
          create);
  static ResolveAccountLinkConflictResponse? _defaultInstance;

  /// The updated state and any remaining conflicts.
  @$pb.TagNumber(1)
  AccountLinkStatus get status => $_getN(0);
  @$pb.TagNumber(1)
  set status(AccountLinkStatus v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStatus() => $_has(0);
  @$pb.TagNumber(1)
  void clearStatus() => clearField(1);
  @$pb.TagNumber(1)
  AccountLinkStatus ensureStatus() => $_ensure(0);
}

/// Request to read a link visible to the caller.
class GetAccountLinkStatusRequest extends $pb.GeneratedMessage {
  factory GetAccountLinkStatusRequest({
    $core.String? linkId,
  }) {
    final $result = create();
    if (linkId != null) {
      $result.linkId = linkId;
    }
    return $result;
  }
  GetAccountLinkStatusRequest._() : super();
  factory GetAccountLinkStatusRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetAccountLinkStatusRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetAccountLinkStatusRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'linkId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetAccountLinkStatusRequest clone() =>
      GetAccountLinkStatusRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetAccountLinkStatusRequest copyWith(
          void Function(GetAccountLinkStatusRequest) updates) =>
      super.copyWith(
              (message) => updates(message as GetAccountLinkStatusRequest))
          as GetAccountLinkStatusRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetAccountLinkStatusRequest create() =>
      GetAccountLinkStatusRequest._();
  GetAccountLinkStatusRequest createEmptyInstance() => create();
  static $pb.PbList<GetAccountLinkStatusRequest> createRepeated() =>
      $pb.PbList<GetAccountLinkStatusRequest>();
  @$core.pragma('dart2js:noInline')
  static GetAccountLinkStatusRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetAccountLinkStatusRequest>(create);
  static GetAccountLinkStatusRequest? _defaultInstance;

  /// Accessible only to one of the two verified identities bound to the link.
  @$pb.TagNumber(1)
  $core.String get linkId => $_getSZ(0);
  @$pb.TagNumber(1)
  set linkId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasLinkId() => $_has(0);
  @$pb.TagNumber(1)
  void clearLinkId() => clearField(1);
}

/// Current state of the requested link.
class GetAccountLinkStatusResponse extends $pb.GeneratedMessage {
  factory GetAccountLinkStatusResponse({
    AccountLinkStatus? status,
  }) {
    final $result = create();
    if (status != null) {
      $result.status = status;
    }
    return $result;
  }
  GetAccountLinkStatusResponse._() : super();
  factory GetAccountLinkStatusResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetAccountLinkStatusResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetAccountLinkStatusResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<AccountLinkStatus>(1, _omitFieldNames ? '' : 'status',
        subBuilder: AccountLinkStatus.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetAccountLinkStatusResponse clone() =>
      GetAccountLinkStatusResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetAccountLinkStatusResponse copyWith(
          void Function(GetAccountLinkStatusResponse) updates) =>
      super.copyWith(
              (message) => updates(message as GetAccountLinkStatusResponse))
          as GetAccountLinkStatusResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetAccountLinkStatusResponse create() =>
      GetAccountLinkStatusResponse._();
  GetAccountLinkStatusResponse createEmptyInstance() => create();
  static $pb.PbList<GetAccountLinkStatusResponse> createRepeated() =>
      $pb.PbList<GetAccountLinkStatusResponse>();
  @$core.pragma('dart2js:noInline')
  static GetAccountLinkStatusResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetAccountLinkStatusResponse>(create);
  static GetAccountLinkStatusResponse? _defaultInstance;

  /// Progress and any unresolved table conflicts.
  @$pb.TagNumber(1)
  AccountLinkStatus get status => $_getN(0);
  @$pb.TagNumber(1)
  set status(AccountLinkStatus v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStatus() => $_has(0);
  @$pb.TagNumber(1)
  void clearStatus() => clearField(1);
  @$pb.TagNumber(1)
  AccountLinkStatus ensureStatus() => $_ensure(0);
}

/// Link progress and the membership conflicts that require a choice.
class AccountLinkStatus extends $pb.GeneratedMessage {
  factory AccountLinkStatus({
    $core.String? linkId,
    AccountLinkPhase? phase,
    $core.Iterable<AccountLinkConflict>? conflicts,
  }) {
    final $result = create();
    if (linkId != null) {
      $result.linkId = linkId;
    }
    if (phase != null) {
      $result.phase = phase;
    }
    if (conflicts != null) {
      $result.conflicts.addAll(conflicts);
    }
    return $result;
  }
  AccountLinkStatus._() : super();
  factory AccountLinkStatus.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory AccountLinkStatus.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'AccountLinkStatus',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'linkId')
    ..e<AccountLinkPhase>(2, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: AccountLinkPhase.ACCOUNT_LINK_PHASE_UNSPECIFIED,
        valueOf: AccountLinkPhase.valueOf,
        enumValues: AccountLinkPhase.values)
    ..pc<AccountLinkConflict>(
        3, _omitFieldNames ? '' : 'conflicts', $pb.PbFieldType.PM,
        subBuilder: AccountLinkConflict.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  AccountLinkStatus clone() => AccountLinkStatus()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  AccountLinkStatus copyWith(void Function(AccountLinkStatus) updates) =>
      super.copyWith((message) => updates(message as AccountLinkStatus))
          as AccountLinkStatus;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static AccountLinkStatus create() => AccountLinkStatus._();
  AccountLinkStatus createEmptyInstance() => create();
  static $pb.PbList<AccountLinkStatus> createRepeated() =>
      $pb.PbList<AccountLinkStatus>();
  @$core.pragma('dart2js:noInline')
  static AccountLinkStatus getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<AccountLinkStatus>(create);
  static AccountLinkStatus? _defaultInstance;

  /// Stable identifier for this account link.
  @$pb.TagNumber(1)
  $core.String get linkId => $_getSZ(0);
  @$pb.TagNumber(1)
  set linkId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasLinkId() => $_has(0);
  @$pb.TagNumber(1)
  void clearLinkId() => clearField(1);

  /// The stage the link has reached.
  @$pb.TagNumber(2)
  AccountLinkPhase get phase => $_getN(1);
  @$pb.TagNumber(2)
  set phase(AccountLinkPhase v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPhase() => $_has(1);
  @$pb.TagNumber(2)
  void clearPhase() => clearField(2);

  /// Tables where both identities are members and a choice is required.
  @$pb.TagNumber(3)
  $core.List<AccountLinkConflict> get conflicts => $_getList(2);
}

/// The conflicting guest and existing-account memberships for one table.
class AccountLinkConflict extends $pb.GeneratedMessage {
  factory AccountLinkConflict({
    $core.String? sessionId,
    $core.String? guestMemberId,
    $core.String? accountMemberId,
    $core.bool? canResolve,
    KeepAccountLinkMembership? requiredChoice,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (guestMemberId != null) {
      $result.guestMemberId = guestMemberId;
    }
    if (accountMemberId != null) {
      $result.accountMemberId = accountMemberId;
    }
    if (canResolve != null) {
      $result.canResolve = canResolve;
    }
    if (requiredChoice != null) {
      $result.requiredChoice = requiredChoice;
    }
    return $result;
  }
  AccountLinkConflict._() : super();
  factory AccountLinkConflict.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory AccountLinkConflict.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'AccountLinkConflict',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'guestMemberId')
    ..aOS(3, _omitFieldNames ? '' : 'accountMemberId')
    ..aOB(4, _omitFieldNames ? '' : 'canResolve')
    ..e<KeepAccountLinkMembership>(
        5, _omitFieldNames ? '' : 'requiredChoice', $pb.PbFieldType.OE,
        defaultOrMaker:
            KeepAccountLinkMembership.KEEP_ACCOUNT_LINK_MEMBERSHIP_UNSPECIFIED,
        valueOf: KeepAccountLinkMembership.valueOf,
        enumValues: KeepAccountLinkMembership.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  AccountLinkConflict clone() => AccountLinkConflict()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  AccountLinkConflict copyWith(void Function(AccountLinkConflict) updates) =>
      super.copyWith((message) => updates(message as AccountLinkConflict))
          as AccountLinkConflict;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static AccountLinkConflict create() => AccountLinkConflict._();
  AccountLinkConflict createEmptyInstance() => create();
  static $pb.PbList<AccountLinkConflict> createRepeated() =>
      $pb.PbList<AccountLinkConflict>();
  @$core.pragma('dart2js:noInline')
  static AccountLinkConflict getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<AccountLinkConflict>(create);
  static AccountLinkConflict? _defaultInstance;

  /// The table holding both memberships.
  @$pb.TagNumber(1)
  $core.String get sessionId => $_getSZ(0);
  @$pb.TagNumber(1)
  set sessionId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSessionId() => $_has(0);
  @$pb.TagNumber(1)
  void clearSessionId() => clearField(1);

  /// The member ID associated with the guest identity.
  @$pb.TagNumber(2)
  $core.String get guestMemberId => $_getSZ(1);
  @$pb.TagNumber(2)
  set guestMemberId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasGuestMemberId() => $_has(1);
  @$pb.TagNumber(2)
  void clearGuestMemberId() => clearField(2);

  /// The member ID associated with the existing account.
  @$pb.TagNumber(3)
  $core.String get accountMemberId => $_getSZ(2);
  @$pb.TagNumber(3)
  set accountMemberId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasAccountMemberId() => $_has(2);
  @$pb.TagNumber(3)
  void clearAccountMemberId() => clearField(3);

  /// False during an active hand. This is advisory; the server rechecks phase.
  @$pb.TagNumber(4)
  $core.bool get canResolve => $_getBF(3);
  @$pb.TagNumber(4)
  set canResolve($core.bool v) {
    $_setBool(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasCanResolve() => $_has(3);
  @$pb.TagNumber(4)
  void clearCanResolve() => clearField(4);

  /// If set, the owner membership must be kept.
  @$pb.TagNumber(5)
  KeepAccountLinkMembership get requiredChoice => $_getN(4);
  @$pb.TagNumber(5)
  set requiredChoice(KeepAccountLinkMembership v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasRequiredChoice() => $_has(4);
  @$pb.TagNumber(5)
  void clearRequiredChoice() => clearField(5);
}

class AccountLinkServiceApi {
  $pb.RpcClient _client;
  AccountLinkServiceApi(this._client);

  $async.Future<BeginAccountLinkResponse> beginAccountLink(
          $pb.ClientContext? ctx, BeginAccountLinkRequest request) =>
      _client.invoke<BeginAccountLinkResponse>(ctx, 'AccountLinkService',
          'BeginAccountLink', request, BeginAccountLinkResponse());
  $async.Future<ResolveAccountLinkConflictResponse> resolveAccountLinkConflict(
          $pb.ClientContext? ctx, ResolveAccountLinkConflictRequest request) =>
      _client.invoke<ResolveAccountLinkConflictResponse>(
          ctx,
          'AccountLinkService',
          'ResolveAccountLinkConflict',
          request,
          ResolveAccountLinkConflictResponse());
  $async.Future<GetAccountLinkStatusResponse> getAccountLinkStatus(
          $pb.ClientContext? ctx, GetAccountLinkStatusRequest request) =>
      _client.invoke<GetAccountLinkStatusResponse>(ctx, 'AccountLinkService',
          'GetAccountLinkStatus', request, GetAccountLinkStatusResponse());
}

class AccountDeletionServiceApi {
  $pb.RpcClient _client;
  AccountDeletionServiceApi(this._client);

  $async.Future<DeleteAccountResponse> deleteAccount(
          $pb.ClientContext? ctx, DeleteAccountRequest request) =>
      _client.invoke<DeleteAccountResponse>(ctx, 'AccountDeletionService',
          'DeleteAccount', request, DeleteAccountResponse());
  $async.Future<GetAccountDeletionStatusResponse> getAccountDeletionStatus(
          $pb.ClientContext? ctx, GetAccountDeletionStatusRequest request) =>
      _client.invoke<GetAccountDeletionStatusResponse>(
          ctx,
          'AccountDeletionService',
          'GetAccountDeletionStatus',
          request,
          GetAccountDeletionStatusResponse());
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
