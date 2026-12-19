//
//  Generated code. Do not modify.
//  source: dekki/card/v1/table.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:fixnum/fixnum.dart' as $fixnum;
import 'package:protobuf/protobuf.dart' as $pb;

import 'big_two.pb.dart' as $4;
import 'common.pb.dart' as $1;
import 'common.pbenum.dart' as $1;
import 'euchre.pb.dart' as $5;
import 'hearts.pb.dart' as $3;
import 'holdem.pb.dart' as $2;
import 'table.pbenum.dart';

export 'table.pbenum.dart';

enum GameRules_Settings { holdEm, hearts, bigTwo, euchre, notSet }

/// The rules for one game run: which game, which pinned rules version,
/// and that game's settings. Exactly one settings field is set.
class GameRules extends $pb.GeneratedMessage {
  factory GameRules({
    $1.Game? game,
    $core.String? rulesVersion,
    $2.HoldEmRules? holdEm,
    $3.HeartsRules? hearts,
    $4.BigTwoRules? bigTwo,
    $5.EuchreRules? euchre,
  }) {
    final $result = create();
    if (game != null) {
      $result.game = game;
    }
    if (rulesVersion != null) {
      $result.rulesVersion = rulesVersion;
    }
    if (holdEm != null) {
      $result.holdEm = holdEm;
    }
    if (hearts != null) {
      $result.hearts = hearts;
    }
    if (bigTwo != null) {
      $result.bigTwo = bigTwo;
    }
    if (euchre != null) {
      $result.euchre = euchre;
    }
    return $result;
  }
  GameRules._() : super();
  factory GameRules.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GameRules.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, GameRules_Settings>
      _GameRules_SettingsByTag = {
    3: GameRules_Settings.holdEm,
    4: GameRules_Settings.hearts,
    5: GameRules_Settings.bigTwo,
    6: GameRules_Settings.euchre,
    0: GameRules_Settings.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GameRules',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [3, 4, 5, 6])
    ..e<$1.Game>(1, _omitFieldNames ? '' : 'game', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Game.GAME_UNSPECIFIED,
        valueOf: $1.Game.valueOf,
        enumValues: $1.Game.values)
    ..aOS(2, _omitFieldNames ? '' : 'rulesVersion')
    ..aOM<$2.HoldEmRules>(3, _omitFieldNames ? '' : 'holdEm',
        subBuilder: $2.HoldEmRules.create)
    ..aOM<$3.HeartsRules>(4, _omitFieldNames ? '' : 'hearts',
        subBuilder: $3.HeartsRules.create)
    ..aOM<$4.BigTwoRules>(5, _omitFieldNames ? '' : 'bigTwo',
        subBuilder: $4.BigTwoRules.create)
    ..aOM<$5.EuchreRules>(6, _omitFieldNames ? '' : 'euchre',
        subBuilder: $5.EuchreRules.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GameRules clone() => GameRules()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GameRules copyWith(void Function(GameRules) updates) =>
      super.copyWith((message) => updates(message as GameRules)) as GameRules;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GameRules create() => GameRules._();
  GameRules createEmptyInstance() => create();
  static $pb.PbList<GameRules> createRepeated() => $pb.PbList<GameRules>();
  @$core.pragma('dart2js:noInline')
  static GameRules getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<GameRules>(create);
  static GameRules? _defaultInstance;

  GameRules_Settings whichSettings() =>
      _GameRules_SettingsByTag[$_whichOneof(0)]!;
  void clearSettings() => clearField($_whichOneof(0));

  /// The game this run plays.
  @$pb.TagNumber(1)
  $1.Game get game => $_getN(0);
  @$pb.TagNumber(1)
  set game($1.Game v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasGame() => $_has(0);
  @$pb.TagNumber(1)
  void clearGame() => clearField(1);

  /// The pinned rules version, for example the rules document's version.
  @$pb.TagNumber(2)
  $core.String get rulesVersion => $_getSZ(1);
  @$pb.TagNumber(2)
  set rulesVersion($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasRulesVersion() => $_has(1);
  @$pb.TagNumber(2)
  void clearRulesVersion() => clearField(2);

  /// Texas Hold'em settings.
  @$pb.TagNumber(3)
  $2.HoldEmRules get holdEm => $_getN(2);
  @$pb.TagNumber(3)
  set holdEm($2.HoldEmRules v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHoldEm() => $_has(2);
  @$pb.TagNumber(3)
  void clearHoldEm() => clearField(3);
  @$pb.TagNumber(3)
  $2.HoldEmRules ensureHoldEm() => $_ensure(2);

  /// Hearts settings.
  @$pb.TagNumber(4)
  $3.HeartsRules get hearts => $_getN(3);
  @$pb.TagNumber(4)
  set hearts($3.HeartsRules v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasHearts() => $_has(3);
  @$pb.TagNumber(4)
  void clearHearts() => clearField(4);
  @$pb.TagNumber(4)
  $3.HeartsRules ensureHearts() => $_ensure(3);

  /// Big Two settings.
  @$pb.TagNumber(5)
  $4.BigTwoRules get bigTwo => $_getN(4);
  @$pb.TagNumber(5)
  set bigTwo($4.BigTwoRules v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasBigTwo() => $_has(4);
  @$pb.TagNumber(5)
  void clearBigTwo() => clearField(5);
  @$pb.TagNumber(5)
  $4.BigTwoRules ensureBigTwo() => $_ensure(4);

  /// Euchre settings.
  @$pb.TagNumber(6)
  $5.EuchreRules get euchre => $_getN(5);
  @$pb.TagNumber(6)
  set euchre($5.EuchreRules v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasEuchre() => $_has(5);
  @$pb.TagNumber(6)
  void clearEuchre() => clearField(6);
  @$pb.TagNumber(6)
  $5.EuchreRules ensureEuchre() => $_ensure(5);
}

/// Request to create a new session (table). The caller becomes its owner.
class CreateSessionRequest extends $pb.GeneratedMessage {
  factory CreateSessionRequest({
    $core.String? requestId,
    $core.String? title,
    $core.String? displayName,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (title != null) {
      $result.title = title;
    }
    if (displayName != null) {
      $result.displayName = displayName;
    }
    return $result;
  }
  CreateSessionRequest._() : super();
  factory CreateSessionRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CreateSessionRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CreateSessionRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'title')
    ..aOS(3, _omitFieldNames ? '' : 'displayName')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CreateSessionRequest clone() =>
      CreateSessionRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CreateSessionRequest copyWith(void Function(CreateSessionRequest) updates) =>
      super.copyWith((message) => updates(message as CreateSessionRequest))
          as CreateSessionRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CreateSessionRequest create() => CreateSessionRequest._();
  CreateSessionRequest createEmptyInstance() => create();
  static $pb.PbList<CreateSessionRequest> createRepeated() =>
      $pb.PbList<CreateSessionRequest>();
  @$core.pragma('dart2js:noInline')
  static CreateSessionRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CreateSessionRequest>(create);
  static CreateSessionRequest? _defaultInstance;

  /// Idempotency key for this request. Must be a UUID; reusing one with a
  /// different payload is an idempotency conflict.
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

  /// The table's title, shown in invites and session lists.
  @$pb.TagNumber(2)
  $core.String get title => $_getSZ(1);
  @$pb.TagNumber(2)
  set title($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasTitle() => $_has(1);
  @$pb.TagNumber(2)
  void clearTitle() => clearField(2);

  /// The creating member's display name.
  @$pb.TagNumber(3)
  $core.String get displayName => $_getSZ(2);
  @$pb.TagNumber(3)
  set displayName($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasDisplayName() => $_has(2);
  @$pb.TagNumber(3)
  void clearDisplayName() => clearField(3);
}

/// Response to creating a session: the new session view and its invite code.
class CreateSessionResponse extends $pb.GeneratedMessage {
  factory CreateSessionResponse({
    SessionView? session,
    $core.String? joinCode,
  }) {
    final $result = create();
    if (session != null) {
      $result.session = session;
    }
    if (joinCode != null) {
      $result.joinCode = joinCode;
    }
    return $result;
  }
  CreateSessionResponse._() : super();
  factory CreateSessionResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CreateSessionResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CreateSessionResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<SessionView>(1, _omitFieldNames ? '' : 'session',
        subBuilder: SessionView.create)
    ..aOS(2, _omitFieldNames ? '' : 'joinCode')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CreateSessionResponse clone() =>
      CreateSessionResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CreateSessionResponse copyWith(
          void Function(CreateSessionResponse) updates) =>
      super.copyWith((message) => updates(message as CreateSessionResponse))
          as CreateSessionResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CreateSessionResponse create() => CreateSessionResponse._();
  CreateSessionResponse createEmptyInstance() => create();
  static $pb.PbList<CreateSessionResponse> createRepeated() =>
      $pb.PbList<CreateSessionResponse>();
  @$core.pragma('dart2js:noInline')
  static CreateSessionResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CreateSessionResponse>(create);
  static CreateSessionResponse? _defaultInstance;

  /// The created session.
  @$pb.TagNumber(1)
  SessionView get session => $_getN(0);
  @$pb.TagNumber(1)
  set session(SessionView v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSession() => $_has(0);
  @$pb.TagNumber(1)
  void clearSession() => clearField(1);
  @$pb.TagNumber(1)
  SessionView ensureSession() => $_ensure(0);

  /// The invite code for this session; share it to let others join.
  @$pb.TagNumber(2)
  $core.String get joinCode => $_getSZ(1);
  @$pb.TagNumber(2)
  set joinCode($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasJoinCode() => $_has(1);
  @$pb.TagNumber(2)
  void clearJoinCode() => clearField(2);
}

/// Request to resolve an invite code to the session it names.
class ResolveInviteRequest extends $pb.GeneratedMessage {
  factory ResolveInviteRequest({
    $core.String? joinCode,
  }) {
    final $result = create();
    if (joinCode != null) {
      $result.joinCode = joinCode;
    }
    return $result;
  }
  ResolveInviteRequest._() : super();
  factory ResolveInviteRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ResolveInviteRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ResolveInviteRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'joinCode')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ResolveInviteRequest clone() =>
      ResolveInviteRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ResolveInviteRequest copyWith(void Function(ResolveInviteRequest) updates) =>
      super.copyWith((message) => updates(message as ResolveInviteRequest))
          as ResolveInviteRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ResolveInviteRequest create() => ResolveInviteRequest._();
  ResolveInviteRequest createEmptyInstance() => create();
  static $pb.PbList<ResolveInviteRequest> createRepeated() =>
      $pb.PbList<ResolveInviteRequest>();
  @$core.pragma('dart2js:noInline')
  static ResolveInviteRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ResolveInviteRequest>(create);
  static ResolveInviteRequest? _defaultInstance;

  /// The invite code to resolve.
  @$pb.TagNumber(1)
  $core.String get joinCode => $_getSZ(0);
  @$pb.TagNumber(1)
  set joinCode($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasJoinCode() => $_has(0);
  @$pb.TagNumber(1)
  void clearJoinCode() => clearField(1);
}

/// Response to resolving an invite code: the session title and authority.
class ResolveInviteResponse extends $pb.GeneratedMessage {
  factory ResolveInviteResponse({
    $core.String? title,
    $1.Authority? authority,
  }) {
    final $result = create();
    if (title != null) {
      $result.title = title;
    }
    if (authority != null) {
      $result.authority = authority;
    }
    return $result;
  }
  ResolveInviteResponse._() : super();
  factory ResolveInviteResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ResolveInviteResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ResolveInviteResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'title')
    ..e<$1.Authority>(2, _omitFieldNames ? '' : 'authority', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Authority.AUTHORITY_UNSPECIFIED,
        valueOf: $1.Authority.valueOf,
        enumValues: $1.Authority.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ResolveInviteResponse clone() =>
      ResolveInviteResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ResolveInviteResponse copyWith(
          void Function(ResolveInviteResponse) updates) =>
      super.copyWith((message) => updates(message as ResolveInviteResponse))
          as ResolveInviteResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ResolveInviteResponse create() => ResolveInviteResponse._();
  ResolveInviteResponse createEmptyInstance() => create();
  static $pb.PbList<ResolveInviteResponse> createRepeated() =>
      $pb.PbList<ResolveInviteResponse>();
  @$core.pragma('dart2js:noInline')
  static ResolveInviteResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ResolveInviteResponse>(create);
  static ResolveInviteResponse? _defaultInstance;

  /// The session's title.
  @$pb.TagNumber(1)
  $core.String get title => $_getSZ(0);
  @$pb.TagNumber(1)
  set title($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasTitle() => $_has(0);
  @$pb.TagNumber(1)
  void clearTitle() => clearField(1);

  /// Where the session's authoritative state lives.
  @$pb.TagNumber(2)
  $1.Authority get authority => $_getN(1);
  @$pb.TagNumber(2)
  set authority($1.Authority v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasAuthority() => $_has(1);
  @$pb.TagNumber(2)
  void clearAuthority() => clearField(2);
}

/// Request to join a session with an invite code.
class JoinSessionRequest extends $pb.GeneratedMessage {
  factory JoinSessionRequest({
    $core.String? requestId,
    $core.String? joinCode,
    $core.String? displayName,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (joinCode != null) {
      $result.joinCode = joinCode;
    }
    if (displayName != null) {
      $result.displayName = displayName;
    }
    return $result;
  }
  JoinSessionRequest._() : super();
  factory JoinSessionRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory JoinSessionRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'JoinSessionRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'joinCode')
    ..aOS(3, _omitFieldNames ? '' : 'displayName')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  JoinSessionRequest clone() => JoinSessionRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  JoinSessionRequest copyWith(void Function(JoinSessionRequest) updates) =>
      super.copyWith((message) => updates(message as JoinSessionRequest))
          as JoinSessionRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static JoinSessionRequest create() => JoinSessionRequest._();
  JoinSessionRequest createEmptyInstance() => create();
  static $pb.PbList<JoinSessionRequest> createRepeated() =>
      $pb.PbList<JoinSessionRequest>();
  @$core.pragma('dart2js:noInline')
  static JoinSessionRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<JoinSessionRequest>(create);
  static JoinSessionRequest? _defaultInstance;

  /// Idempotency key for this request. Must be a UUID; reusing one with a
  /// different payload is an idempotency conflict.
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

  /// The invite code for the session to join.
  @$pb.TagNumber(2)
  $core.String get joinCode => $_getSZ(1);
  @$pb.TagNumber(2)
  set joinCode($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasJoinCode() => $_has(1);
  @$pb.TagNumber(2)
  void clearJoinCode() => clearField(2);

  /// The joining member's display name.
  @$pb.TagNumber(3)
  $core.String get displayName => $_getSZ(2);
  @$pb.TagNumber(3)
  set displayName($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasDisplayName() => $_has(2);
  @$pb.TagNumber(3)
  void clearDisplayName() => clearField(3);
}

/// Response to joining a session: the session view for the new member.
class JoinSessionResponse extends $pb.GeneratedMessage {
  factory JoinSessionResponse({
    SessionView? session,
  }) {
    final $result = create();
    if (session != null) {
      $result.session = session;
    }
    return $result;
  }
  JoinSessionResponse._() : super();
  factory JoinSessionResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory JoinSessionResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'JoinSessionResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<SessionView>(1, _omitFieldNames ? '' : 'session',
        subBuilder: SessionView.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  JoinSessionResponse clone() => JoinSessionResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  JoinSessionResponse copyWith(void Function(JoinSessionResponse) updates) =>
      super.copyWith((message) => updates(message as JoinSessionResponse))
          as JoinSessionResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static JoinSessionResponse create() => JoinSessionResponse._();
  JoinSessionResponse createEmptyInstance() => create();
  static $pb.PbList<JoinSessionResponse> createRepeated() =>
      $pb.PbList<JoinSessionResponse>();
  @$core.pragma('dart2js:noInline')
  static JoinSessionResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<JoinSessionResponse>(create);
  static JoinSessionResponse? _defaultInstance;

  /// The joined session, as seen by the new member.
  @$pb.TagNumber(1)
  SessionView get session => $_getN(0);
  @$pb.TagNumber(1)
  set session(SessionView v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSession() => $_has(0);
  @$pb.TagNumber(1)
  void clearSession() => clearField(1);
  @$pb.TagNumber(1)
  SessionView ensureSession() => $_ensure(0);
}

/// Request for the rule catalog: the games and rule options a table can run.
class GetRuleCatalogRequest extends $pb.GeneratedMessage {
  factory GetRuleCatalogRequest() => create();
  GetRuleCatalogRequest._() : super();
  factory GetRuleCatalogRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetRuleCatalogRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetRuleCatalogRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetRuleCatalogRequest clone() =>
      GetRuleCatalogRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetRuleCatalogRequest copyWith(
          void Function(GetRuleCatalogRequest) updates) =>
      super.copyWith((message) => updates(message as GetRuleCatalogRequest))
          as GetRuleCatalogRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetRuleCatalogRequest create() => GetRuleCatalogRequest._();
  GetRuleCatalogRequest createEmptyInstance() => create();
  static $pb.PbList<GetRuleCatalogRequest> createRepeated() =>
      $pb.PbList<GetRuleCatalogRequest>();
  @$core.pragma('dart2js:noInline')
  static GetRuleCatalogRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetRuleCatalogRequest>(create);
  static GetRuleCatalogRequest? _defaultInstance;
}

/// Response to the rule catalog request.
class GetRuleCatalogResponse extends $pb.GeneratedMessage {
  factory GetRuleCatalogResponse({
    $core.Iterable<RuleOption>? options,
  }) {
    final $result = create();
    if (options != null) {
      $result.options.addAll(options);
    }
    return $result;
  }
  GetRuleCatalogResponse._() : super();
  factory GetRuleCatalogResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetRuleCatalogResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetRuleCatalogResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<RuleOption>(1, _omitFieldNames ? '' : 'options', $pb.PbFieldType.PM,
        subBuilder: RuleOption.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetRuleCatalogResponse clone() =>
      GetRuleCatalogResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetRuleCatalogResponse copyWith(
          void Function(GetRuleCatalogResponse) updates) =>
      super.copyWith((message) => updates(message as GetRuleCatalogResponse))
          as GetRuleCatalogResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetRuleCatalogResponse create() => GetRuleCatalogResponse._();
  GetRuleCatalogResponse createEmptyInstance() => create();
  static $pb.PbList<GetRuleCatalogResponse> createRepeated() =>
      $pb.PbList<GetRuleCatalogResponse>();
  @$core.pragma('dart2js:noInline')
  static GetRuleCatalogResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetRuleCatalogResponse>(create);
  static GetRuleCatalogResponse? _defaultInstance;

  /// One option per playable game and rules variant.
  @$pb.TagNumber(1)
  $core.List<RuleOption> get options => $_getList(0);
}

/// One playable option in the rule catalog.
class RuleOption extends $pb.GeneratedMessage {
  factory RuleOption({
    GameRules? defaults,
    $core.int? minPlayers,
    $core.int? maxPlayers,
    $core.bool? usesBetting,
  }) {
    final $result = create();
    if (defaults != null) {
      $result.defaults = defaults;
    }
    if (minPlayers != null) {
      $result.minPlayers = minPlayers;
    }
    if (maxPlayers != null) {
      $result.maxPlayers = maxPlayers;
    }
    if (usesBetting != null) {
      $result.usesBetting = usesBetting;
    }
    return $result;
  }
  RuleOption._() : super();
  factory RuleOption.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory RuleOption.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'RuleOption',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<GameRules>(1, _omitFieldNames ? '' : 'defaults',
        subBuilder: GameRules.create)
    ..a<$core.int>(2, _omitFieldNames ? '' : 'minPlayers', $pb.PbFieldType.OU3)
    ..a<$core.int>(3, _omitFieldNames ? '' : 'maxPlayers', $pb.PbFieldType.OU3)
    ..aOB(4, _omitFieldNames ? '' : 'usesBetting')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  RuleOption clone() => RuleOption()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  RuleOption copyWith(void Function(RuleOption) updates) =>
      super.copyWith((message) => updates(message as RuleOption)) as RuleOption;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static RuleOption create() => RuleOption._();
  RuleOption createEmptyInstance() => create();
  static $pb.PbList<RuleOption> createRepeated() => $pb.PbList<RuleOption>();
  @$core.pragma('dart2js:noInline')
  static RuleOption getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<RuleOption>(create);
  static RuleOption? _defaultInstance;

  /// The default rules for this option.
  @$pb.TagNumber(1)
  GameRules get defaults => $_getN(0);
  @$pb.TagNumber(1)
  set defaults(GameRules v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasDefaults() => $_has(0);
  @$pb.TagNumber(1)
  void clearDefaults() => clearField(1);
  @$pb.TagNumber(1)
  GameRules ensureDefaults() => $_ensure(0);

  /// The fewest players this option supports.
  @$pb.TagNumber(2)
  $core.int get minPlayers => $_getIZ(1);
  @$pb.TagNumber(2)
  set minPlayers($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasMinPlayers() => $_has(1);
  @$pb.TagNumber(2)
  void clearMinPlayers() => clearField(2);

  /// The most players this option supports.
  @$pb.TagNumber(3)
  $core.int get maxPlayers => $_getIZ(2);
  @$pb.TagNumber(3)
  set maxPlayers($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasMaxPlayers() => $_has(2);
  @$pb.TagNumber(3)
  void clearMaxPlayers() => clearField(3);

  /// Whether this option uses chip betting.
  @$pb.TagNumber(4)
  $core.bool get usesBetting => $_getBF(3);
  @$pb.TagNumber(4)
  set usesBetting($core.bool v) {
    $_setBool(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasUsesBetting() => $_has(3);
  @$pb.TagNumber(4)
  void clearUsesBetting() => clearField(4);
}

/// Request for the current view of one session.
class GetSessionRequest extends $pb.GeneratedMessage {
  factory GetSessionRequest({
    $core.String? sessionId,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    return $result;
  }
  GetSessionRequest._() : super();
  factory GetSessionRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetSessionRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetSessionRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetSessionRequest clone() => GetSessionRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetSessionRequest copyWith(void Function(GetSessionRequest) updates) =>
      super.copyWith((message) => updates(message as GetSessionRequest))
          as GetSessionRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetSessionRequest create() => GetSessionRequest._();
  GetSessionRequest createEmptyInstance() => create();
  static $pb.PbList<GetSessionRequest> createRepeated() =>
      $pb.PbList<GetSessionRequest>();
  @$core.pragma('dart2js:noInline')
  static GetSessionRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetSessionRequest>(create);
  static GetSessionRequest? _defaultInstance;

  /// The session to fetch.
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
}

/// Report a member's display name or a table title (#71). The report queue
/// is append-only and carries no game state: no cards, hands, stacks or
/// invite codes. `reported_member_id` empty means the report targets the
/// table title itself. `detail` is free text, at most 500 characters.
class ReportNameRequest extends $pb.GeneratedMessage {
  factory ReportNameRequest({
    $core.String? requestId,
    $core.String? sessionId,
    $core.String? reportedMemberId,
    ReportReason? reason,
    $core.String? detail,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (reportedMemberId != null) {
      $result.reportedMemberId = reportedMemberId;
    }
    if (reason != null) {
      $result.reason = reason;
    }
    if (detail != null) {
      $result.detail = detail;
    }
    return $result;
  }
  ReportNameRequest._() : super();
  factory ReportNameRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ReportNameRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ReportNameRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'sessionId')
    ..aOS(3, _omitFieldNames ? '' : 'reportedMemberId')
    ..e<ReportReason>(4, _omitFieldNames ? '' : 'reason', $pb.PbFieldType.OE,
        defaultOrMaker: ReportReason.REPORT_REASON_UNSPECIFIED,
        valueOf: ReportReason.valueOf,
        enumValues: ReportReason.values)
    ..aOS(5, _omitFieldNames ? '' : 'detail')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ReportNameRequest clone() => ReportNameRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ReportNameRequest copyWith(void Function(ReportNameRequest) updates) =>
      super.copyWith((message) => updates(message as ReportNameRequest))
          as ReportNameRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ReportNameRequest create() => ReportNameRequest._();
  ReportNameRequest createEmptyInstance() => create();
  static $pb.PbList<ReportNameRequest> createRepeated() =>
      $pb.PbList<ReportNameRequest>();
  @$core.pragma('dart2js:noInline')
  static ReportNameRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ReportNameRequest>(create);
  static ReportNameRequest? _defaultInstance;

  /// Idempotency key for this request. Must be a UUID; reusing one with a
  /// different payload is an idempotency conflict.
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

  /// The session the report is about.
  @$pb.TagNumber(2)
  $core.String get sessionId => $_getSZ(1);
  @$pb.TagNumber(2)
  set sessionId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSessionId() => $_has(1);
  @$pb.TagNumber(2)
  void clearSessionId() => clearField(2);

  /// The reported member; empty when the report targets the table title.
  @$pb.TagNumber(3)
  $core.String get reportedMemberId => $_getSZ(2);
  @$pb.TagNumber(3)
  set reportedMemberId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasReportedMemberId() => $_has(2);
  @$pb.TagNumber(3)
  void clearReportedMemberId() => clearField(3);

  /// Why the name is being reported.
  @$pb.TagNumber(4)
  ReportReason get reason => $_getN(3);
  @$pb.TagNumber(4)
  set reason(ReportReason v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasReason() => $_has(3);
  @$pb.TagNumber(4)
  void clearReason() => clearField(4);

  /// Free-text detail, at most 500 characters.
  @$pb.TagNumber(5)
  $core.String get detail => $_getSZ(4);
  @$pb.TagNumber(5)
  set detail($core.String v) {
    $_setString(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasDetail() => $_has(4);
  @$pb.TagNumber(5)
  void clearDetail() => clearField(5);
}

/// Response to reporting a name: the report's identifier.
class ReportNameResponse extends $pb.GeneratedMessage {
  factory ReportNameResponse({
    $core.String? reportId,
  }) {
    final $result = create();
    if (reportId != null) {
      $result.reportId = reportId;
    }
    return $result;
  }
  ReportNameResponse._() : super();
  factory ReportNameResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ReportNameResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ReportNameResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'reportId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ReportNameResponse clone() => ReportNameResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ReportNameResponse copyWith(void Function(ReportNameResponse) updates) =>
      super.copyWith((message) => updates(message as ReportNameResponse))
          as ReportNameResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ReportNameResponse create() => ReportNameResponse._();
  ReportNameResponse createEmptyInstance() => create();
  static $pb.PbList<ReportNameResponse> createRepeated() =>
      $pb.PbList<ReportNameResponse>();
  @$core.pragma('dart2js:noInline')
  static ReportNameResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ReportNameResponse>(create);
  static ReportNameResponse? _defaultInstance;

  /// The identifier of the recorded report.
  @$pb.TagNumber(1)
  $core.String get reportId => $_getSZ(0);
  @$pb.TagNumber(1)
  set reportId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasReportId() => $_has(0);
  @$pb.TagNumber(1)
  void clearReportId() => clearField(1);
}

/// Block a member (#71). Blocking is per-account, not per-table: the
/// caller blocks the principal bound to `member_id` on this session
/// (the member may already have left or been removed). A blocked member
/// is hidden from the caller's Recent tables, and neither side can join
/// a new table where the other is already a member. Blocking never
/// removes anyone already seated and is not visible to the blocked
/// member. Re-blocking is a no-op.
class BlockMemberRequest extends $pb.GeneratedMessage {
  factory BlockMemberRequest({
    $core.String? requestId,
    $core.String? sessionId,
    $core.String? memberId,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (memberId != null) {
      $result.memberId = memberId;
    }
    return $result;
  }
  BlockMemberRequest._() : super();
  factory BlockMemberRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BlockMemberRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BlockMemberRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'sessionId')
    ..aOS(3, _omitFieldNames ? '' : 'memberId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BlockMemberRequest clone() => BlockMemberRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BlockMemberRequest copyWith(void Function(BlockMemberRequest) updates) =>
      super.copyWith((message) => updates(message as BlockMemberRequest))
          as BlockMemberRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BlockMemberRequest create() => BlockMemberRequest._();
  BlockMemberRequest createEmptyInstance() => create();
  static $pb.PbList<BlockMemberRequest> createRepeated() =>
      $pb.PbList<BlockMemberRequest>();
  @$core.pragma('dart2js:noInline')
  static BlockMemberRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BlockMemberRequest>(create);
  static BlockMemberRequest? _defaultInstance;

  /// Idempotency key for this request. Must be a UUID. The operation is
  /// naturally idempotent: retrying returns the same resulting state.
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

  /// The session whose member is being blocked.
  @$pb.TagNumber(2)
  $core.String get sessionId => $_getSZ(1);
  @$pb.TagNumber(2)
  set sessionId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSessionId() => $_has(1);
  @$pb.TagNumber(2)
  void clearSessionId() => clearField(2);

  /// The member to block.
  @$pb.TagNumber(3)
  $core.String get memberId => $_getSZ(2);
  @$pb.TagNumber(3)
  set memberId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasMemberId() => $_has(2);
  @$pb.TagNumber(3)
  void clearMemberId() => clearField(3);
}

/// Response to blocking a member: the resulting block state.
class BlockMemberResponse extends $pb.GeneratedMessage {
  factory BlockMemberResponse({
    $core.bool? blocked,
  }) {
    final $result = create();
    if (blocked != null) {
      $result.blocked = blocked;
    }
    return $result;
  }
  BlockMemberResponse._() : super();
  factory BlockMemberResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BlockMemberResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BlockMemberResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'blocked')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BlockMemberResponse clone() => BlockMemberResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BlockMemberResponse copyWith(void Function(BlockMemberResponse) updates) =>
      super.copyWith((message) => updates(message as BlockMemberResponse))
          as BlockMemberResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BlockMemberResponse create() => BlockMemberResponse._();
  BlockMemberResponse createEmptyInstance() => create();
  static $pb.PbList<BlockMemberResponse> createRepeated() =>
      $pb.PbList<BlockMemberResponse>();
  @$core.pragma('dart2js:noInline')
  static BlockMemberResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BlockMemberResponse>(create);
  static BlockMemberResponse? _defaultInstance;

  /// Whether the member is now blocked by the caller.
  @$pb.TagNumber(1)
  $core.bool get blocked => $_getBF(0);
  @$pb.TagNumber(1)
  set blocked($core.bool v) {
    $_setBool(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasBlocked() => $_has(0);
  @$pb.TagNumber(1)
  void clearBlocked() => clearField(1);
}

/// Unblock a member the caller previously blocked (#71). Unblocking a
/// member who is not blocked is a no-op.
class UnblockMemberRequest extends $pb.GeneratedMessage {
  factory UnblockMemberRequest({
    $core.String? requestId,
    $core.String? sessionId,
    $core.String? memberId,
  }) {
    final $result = create();
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (memberId != null) {
      $result.memberId = memberId;
    }
    return $result;
  }
  UnblockMemberRequest._() : super();
  factory UnblockMemberRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory UnblockMemberRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'UnblockMemberRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'requestId')
    ..aOS(2, _omitFieldNames ? '' : 'sessionId')
    ..aOS(3, _omitFieldNames ? '' : 'memberId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  UnblockMemberRequest clone() =>
      UnblockMemberRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  UnblockMemberRequest copyWith(void Function(UnblockMemberRequest) updates) =>
      super.copyWith((message) => updates(message as UnblockMemberRequest))
          as UnblockMemberRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static UnblockMemberRequest create() => UnblockMemberRequest._();
  UnblockMemberRequest createEmptyInstance() => create();
  static $pb.PbList<UnblockMemberRequest> createRepeated() =>
      $pb.PbList<UnblockMemberRequest>();
  @$core.pragma('dart2js:noInline')
  static UnblockMemberRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<UnblockMemberRequest>(create);
  static UnblockMemberRequest? _defaultInstance;

  /// Idempotency key for this request. Must be a UUID. The operation is
  /// naturally idempotent: retrying returns the same resulting state.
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

  /// The session whose member is being unblocked.
  @$pb.TagNumber(2)
  $core.String get sessionId => $_getSZ(1);
  @$pb.TagNumber(2)
  set sessionId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSessionId() => $_has(1);
  @$pb.TagNumber(2)
  void clearSessionId() => clearField(2);

  /// The member to unblock.
  @$pb.TagNumber(3)
  $core.String get memberId => $_getSZ(2);
  @$pb.TagNumber(3)
  set memberId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasMemberId() => $_has(2);
  @$pb.TagNumber(3)
  void clearMemberId() => clearField(3);
}

/// Response to unblocking a member: the resulting block state.
class UnblockMemberResponse extends $pb.GeneratedMessage {
  factory UnblockMemberResponse({
    $core.bool? blocked,
  }) {
    final $result = create();
    if (blocked != null) {
      $result.blocked = blocked;
    }
    return $result;
  }
  UnblockMemberResponse._() : super();
  factory UnblockMemberResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory UnblockMemberResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'UnblockMemberResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'blocked')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  UnblockMemberResponse clone() =>
      UnblockMemberResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  UnblockMemberResponse copyWith(
          void Function(UnblockMemberResponse) updates) =>
      super.copyWith((message) => updates(message as UnblockMemberResponse))
          as UnblockMemberResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static UnblockMemberResponse create() => UnblockMemberResponse._();
  UnblockMemberResponse createEmptyInstance() => create();
  static $pb.PbList<UnblockMemberResponse> createRepeated() =>
      $pb.PbList<UnblockMemberResponse>();
  @$core.pragma('dart2js:noInline')
  static UnblockMemberResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<UnblockMemberResponse>(create);
  static UnblockMemberResponse? _defaultInstance;

  /// Whether the member is now blocked by the caller.
  @$pb.TagNumber(1)
  $core.bool get blocked => $_getBF(0);
  @$pb.TagNumber(1)
  set blocked($core.bool v) {
    $_setBool(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasBlocked() => $_has(0);
  @$pb.TagNumber(1)
  void clearBlocked() => clearField(1);
}

/// Response to fetching a session: the current session view.
class GetSessionResponse extends $pb.GeneratedMessage {
  factory GetSessionResponse({
    SessionView? session,
  }) {
    final $result = create();
    if (session != null) {
      $result.session = session;
    }
    return $result;
  }
  GetSessionResponse._() : super();
  factory GetSessionResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetSessionResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetSessionResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<SessionView>(1, _omitFieldNames ? '' : 'session',
        subBuilder: SessionView.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetSessionResponse clone() => GetSessionResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetSessionResponse copyWith(void Function(GetSessionResponse) updates) =>
      super.copyWith((message) => updates(message as GetSessionResponse))
          as GetSessionResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetSessionResponse create() => GetSessionResponse._();
  GetSessionResponse createEmptyInstance() => create();
  static $pb.PbList<GetSessionResponse> createRepeated() =>
      $pb.PbList<GetSessionResponse>();
  @$core.pragma('dart2js:noInline')
  static GetSessionResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetSessionResponse>(create);
  static GetSessionResponse? _defaultInstance;

  /// The requested session.
  @$pb.TagNumber(1)
  SessionView get session => $_getN(0);
  @$pb.TagNumber(1)
  set session(SessionView v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSession() => $_has(0);
  @$pb.TagNumber(1)
  void clearSession() => clearField(1);
  @$pb.TagNumber(1)
  SessionView ensureSession() => $_ensure(0);
}

/// The current view of a session, as seen by the requesting member. Hidden
/// information (other members' cards, the join code for members without
/// invite-management permission) is omitted or redacted.
class SessionView extends $pb.GeneratedMessage {
  factory SessionView({
    $core.String? sessionId,
    $core.String? title,
    $fixnum.Int64? stateVersion,
    $fixnum.Int64? eventCursor,
    $fixnum.Int64? authorityEpoch,
    $1.Authority? authority,
    $1.Phase? phase,
    $core.String? ownerMemberId,
    $core.String? viewerMemberId,
    $core.Iterable<MemberView>? members,
    GameRules? selectedRules,
    HandView? activeHand,
    $core.String? joinCode,
    $fixnum.Int64? defaultStack,
    $core.String? gameRunId,
    $core.Iterable<$1.GameScore>? gameScores,
    $core.String? leaderMemberId,
    $core.Iterable<SavedRunScore>? savedRunScores,
    $core.int? turnTimerSeconds,
    ChipLimits? chipLimits,
    $core.Iterable<$core.int>? computerSeats,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (title != null) {
      $result.title = title;
    }
    if (stateVersion != null) {
      $result.stateVersion = stateVersion;
    }
    if (eventCursor != null) {
      $result.eventCursor = eventCursor;
    }
    if (authorityEpoch != null) {
      $result.authorityEpoch = authorityEpoch;
    }
    if (authority != null) {
      $result.authority = authority;
    }
    if (phase != null) {
      $result.phase = phase;
    }
    if (ownerMemberId != null) {
      $result.ownerMemberId = ownerMemberId;
    }
    if (viewerMemberId != null) {
      $result.viewerMemberId = viewerMemberId;
    }
    if (members != null) {
      $result.members.addAll(members);
    }
    if (selectedRules != null) {
      $result.selectedRules = selectedRules;
    }
    if (activeHand != null) {
      $result.activeHand = activeHand;
    }
    if (joinCode != null) {
      $result.joinCode = joinCode;
    }
    if (defaultStack != null) {
      $result.defaultStack = defaultStack;
    }
    if (gameRunId != null) {
      $result.gameRunId = gameRunId;
    }
    if (gameScores != null) {
      $result.gameScores.addAll(gameScores);
    }
    if (leaderMemberId != null) {
      $result.leaderMemberId = leaderMemberId;
    }
    if (savedRunScores != null) {
      $result.savedRunScores.addAll(savedRunScores);
    }
    if (turnTimerSeconds != null) {
      $result.turnTimerSeconds = turnTimerSeconds;
    }
    if (chipLimits != null) {
      $result.chipLimits = chipLimits;
    }
    if (computerSeats != null) {
      $result.computerSeats.addAll(computerSeats);
    }
    return $result;
  }
  SessionView._() : super();
  factory SessionView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SessionView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SessionView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'title')
    ..a<$fixnum.Int64>(
        3, _omitFieldNames ? '' : 'stateVersion', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        4, _omitFieldNames ? '' : 'eventCursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        5, _omitFieldNames ? '' : 'authorityEpoch', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..e<$1.Authority>(6, _omitFieldNames ? '' : 'authority', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Authority.AUTHORITY_UNSPECIFIED,
        valueOf: $1.Authority.valueOf,
        enumValues: $1.Authority.values)
    ..e<$1.Phase>(7, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Phase.PHASE_UNSPECIFIED,
        valueOf: $1.Phase.valueOf,
        enumValues: $1.Phase.values)
    ..aOS(8, _omitFieldNames ? '' : 'ownerMemberId')
    ..aOS(9, _omitFieldNames ? '' : 'viewerMemberId')
    ..pc<MemberView>(10, _omitFieldNames ? '' : 'members', $pb.PbFieldType.PM,
        subBuilder: MemberView.create)
    ..aOM<GameRules>(11, _omitFieldNames ? '' : 'selectedRules',
        subBuilder: GameRules.create)
    ..aOM<HandView>(12, _omitFieldNames ? '' : 'activeHand',
        subBuilder: HandView.create)
    ..aOS(13, _omitFieldNames ? '' : 'joinCode')
    ..a<$fixnum.Int64>(
        14, _omitFieldNames ? '' : 'defaultStack', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOS(15, _omitFieldNames ? '' : 'gameRunId')
    ..pc<$1.GameScore>(
        16, _omitFieldNames ? '' : 'gameScores', $pb.PbFieldType.PM,
        subBuilder: $1.GameScore.create)
    ..aOS(17, _omitFieldNames ? '' : 'leaderMemberId')
    ..pc<SavedRunScore>(
        18, _omitFieldNames ? '' : 'savedRunScores', $pb.PbFieldType.PM,
        subBuilder: SavedRunScore.create)
    ..a<$core.int>(
        19, _omitFieldNames ? '' : 'turnTimerSeconds', $pb.PbFieldType.OU3)
    ..aOM<ChipLimits>(20, _omitFieldNames ? '' : 'chipLimits',
        subBuilder: ChipLimits.create)
    ..p<$core.int>(
        21, _omitFieldNames ? '' : 'computerSeats', $pb.PbFieldType.KU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SessionView clone() => SessionView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SessionView copyWith(void Function(SessionView) updates) =>
      super.copyWith((message) => updates(message as SessionView))
          as SessionView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SessionView create() => SessionView._();
  SessionView createEmptyInstance() => create();
  static $pb.PbList<SessionView> createRepeated() => $pb.PbList<SessionView>();
  @$core.pragma('dart2js:noInline')
  static SessionView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SessionView>(create);
  static SessionView? _defaultInstance;

  /// The session's identifier.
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

  /// The table's title.
  @$pb.TagNumber(2)
  $core.String get title => $_getSZ(1);
  @$pb.TagNumber(2)
  set title($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasTitle() => $_has(1);
  @$pb.TagNumber(2)
  void clearTitle() => clearField(2);

  /// Monotonic version of the session state; increments on every accepted change.
  @$pb.TagNumber(3)
  $fixnum.Int64 get stateVersion => $_getI64(2);
  @$pb.TagNumber(3)
  set stateVersion($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasStateVersion() => $_has(2);
  @$pb.TagNumber(3)
  void clearStateVersion() => clearField(3);

  /// Cursor of the latest event; pass as `after_cursor` to read newer events.
  @$pb.TagNumber(4)
  $fixnum.Int64 get eventCursor => $_getI64(3);
  @$pb.TagNumber(4)
  set eventCursor($fixnum.Int64 v) {
    $_setInt64(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasEventCursor() => $_has(3);
  @$pb.TagNumber(4)
  void clearEventCursor() => clearField(4);

  /// Epoch of the session's authority, incremented when authority moves; a
  /// deadline or view from an older epoch is stale.
  @$pb.TagNumber(5)
  $fixnum.Int64 get authorityEpoch => $_getI64(4);
  @$pb.TagNumber(5)
  set authorityEpoch($fixnum.Int64 v) {
    $_setInt64(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasAuthorityEpoch() => $_has(4);
  @$pb.TagNumber(5)
  void clearAuthorityEpoch() => clearField(5);

  /// Where the session's authoritative state lives.
  @$pb.TagNumber(6)
  $1.Authority get authority => $_getN(5);
  @$pb.TagNumber(6)
  set authority($1.Authority v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasAuthority() => $_has(5);
  @$pb.TagNumber(6)
  void clearAuthority() => clearField(6);

  /// The session's lifecycle phase.
  @$pb.TagNumber(7)
  $1.Phase get phase => $_getN(6);
  @$pb.TagNumber(7)
  set phase($1.Phase v) {
    setField(7, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasPhase() => $_has(6);
  @$pb.TagNumber(7)
  void clearPhase() => clearField(7);

  /// The member id of the session owner.
  @$pb.TagNumber(8)
  $core.String get ownerMemberId => $_getSZ(7);
  @$pb.TagNumber(8)
  set ownerMemberId($core.String v) {
    $_setString(7, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasOwnerMemberId() => $_has(7);
  @$pb.TagNumber(8)
  void clearOwnerMemberId() => clearField(8);

  /// The member id of the requesting member (the viewer).
  @$pb.TagNumber(9)
  $core.String get viewerMemberId => $_getSZ(8);
  @$pb.TagNumber(9)
  set viewerMemberId($core.String v) {
    $_setString(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasViewerMemberId() => $_has(8);
  @$pb.TagNumber(9)
  void clearViewerMemberId() => clearField(9);

  /// The session's members.
  @$pb.TagNumber(10)
  $core.List<MemberView> get members => $_getList(9);

  /// The rules of the selected game.
  @$pb.TagNumber(11)
  GameRules get selectedRules => $_getN(10);
  @$pb.TagNumber(11)
  set selectedRules(GameRules v) {
    setField(11, v);
  }

  @$pb.TagNumber(11)
  $core.bool hasSelectedRules() => $_has(10);
  @$pb.TagNumber(11)
  void clearSelectedRules() => clearField(11);
  @$pb.TagNumber(11)
  GameRules ensureSelectedRules() => $_ensure(10);

  /// The hand in progress, when a hand is running.
  @$pb.TagNumber(12)
  HandView get activeHand => $_getN(11);
  @$pb.TagNumber(12)
  set activeHand(HandView v) {
    setField(12, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasActiveHand() => $_has(11);
  @$pb.TagNumber(12)
  void clearActiveHand() => clearField(12);
  @$pb.TagNumber(12)
  HandView ensureActiveHand() => $_ensure(11);

  /// Available only to members with invite-management permission.
  @$pb.TagNumber(13)
  $core.String get joinCode => $_getSZ(12);
  @$pb.TagNumber(13)
  set joinCode($core.String v) {
    $_setString(12, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasJoinCode() => $_has(12);
  @$pb.TagNumber(13)
  void clearJoinCode() => clearField(13);

  /// The default chip stack for members of this session.
  @$pb.TagNumber(14)
  $fixnum.Int64 get defaultStack => $_getI64(13);
  @$pb.TagNumber(14)
  set defaultStack($fixnum.Int64 v) {
    $_setInt64(13, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasDefaultStack() => $_has(13);
  @$pb.TagNumber(14)
  void clearDefaultStack() => clearField(14);

  /// The identifier of the current game run, when a game is selected.
  @$pb.TagNumber(15)
  $core.String get gameRunId => $_getSZ(14);
  @$pb.TagNumber(15)
  set gameRunId($core.String v) {
    $_setString(14, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasGameRunId() => $_has(14);
  @$pb.TagNumber(15)
  void clearGameRunId() => clearField(15);

  /// Scores per game, shared by the members listed in each score.
  @$pb.TagNumber(16)
  $core.List<$1.GameScore> get gameScores => $_getList(15);

  /// The member id of the current leader: the owner while connected,
  /// otherwise a connected member acting as leader (#87,
  /// spec/PresenceLeadership.tla). Absent when nobody is connected.
  /// Clients must not assume the leader is the owner; while the owner
  /// is Away this is the acting leader, and the owner retakes the
  /// lead the moment they act again.
  @$pb.TagNumber(17)
  $core.String get leaderMemberId => $_getSZ(16);
  @$pb.TagNumber(17)
  set leaderMemberId($core.String v) {
    $_setString(16, v);
  }

  @$pb.TagNumber(17)
  $core.bool hasLeaderMemberId() => $_has(16);
  @$pb.TagNumber(17)
  void clearLeaderMemberId() => clearField(17);

  /// Each game's most recent finished run scores on this table, saved
  /// when a switch leaves that game (#84, #116). One entry per game
  /// that has run and been switched away from; a game with no entry
  /// has no saved run. The live run's scores are `game_scores`; the
  /// switch preview shows these as the scores kept for the target
  /// game. Member ids name who earned the score, so the entry stays
  /// correct after the switch reseats the table.
  @$pb.TagNumber(18)
  $core.List<SavedRunScore> get savedRunScores => $_getList(17);

  /// The host turn-timer table setting (#581): seconds per turn (15,
  /// 30, 60 or 120), absent when the timer is off (the default). This
  /// is the setting the next deal pins; a hand in progress keeps the
  /// timer it was dealt under. It is not a deadline: the acting
  /// member's deadline, when one is running, is
  /// `HandView.turn_deadline_unix_ms`.
  @$pb.TagNumber(19)
  $core.int get turnTimerSeconds => $_getIZ(18);
  @$pb.TagNumber(19)
  set turnTimerSeconds($core.int v) {
    $_setUnsignedInt32(18, v);
  }

  @$pb.TagNumber(19)
  $core.bool hasTurnTimerSeconds() => $_has(18);
  @$pb.TagNumber(19)
  void clearTurnTimerSeconds() => clearField(19);

  /// The table's chip limits and how many chips it has issued (#100),
  /// so the host chips sheet can explain an over-limit adjustment
  /// before sending it. The server still enforces every limit at
  /// commit; absent from a server that predates the field, in which
  /// case the client skips the limit checks and relies on the refusal.
  @$pb.TagNumber(20)
  ChipLimits get chipLimits => $_getN(19);
  @$pb.TagNumber(20)
  set chipLimits(ChipLimits v) {
    setField(20, v);
  }

  @$pb.TagNumber(20)
  $core.bool hasChipLimits() => $_has(19);
  @$pb.TagNumber(20)
  void clearChipLimits() => clearField(20);
  @$pb.TagNumber(20)
  ChipLimits ensureChipLimits() => $_ensure(19);

  /// The seat numbers (1-based, in seat order) held by computer
  /// players (#1563, #1564, spec/ComputerSeats.tla). A computer seat
  /// holds no member, so it never appears in `members`; clients mark
  /// these seats as computer players. Empty when every seat is a
  /// member or open, and absent from a server that predates the field.
  @$pb.TagNumber(21)
  $core.List<$core.int> get computerSeats => $_getList(20);
}

/// The table's chip limits (#100, `dekki_ledger::Limits`). Every amount
/// is at most 2^53 - 1, so it is exact in a JSON number.
class ChipLimits extends $pb.GeneratedMessage {
  factory ChipLimits({
    $fixnum.Int64? tableMaximum,
    $fixnum.Int64? ceiling,
    $fixnum.Int64? issued,
  }) {
    final $result = create();
    if (tableMaximum != null) {
      $result.tableMaximum = tableMaximum;
    }
    if (ceiling != null) {
      $result.ceiling = ceiling;
    }
    if (issued != null) {
      $result.issued = issued;
    }
    return $result;
  }
  ChipLimits._() : super();
  factory ChipLimits.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ChipLimits.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ChipLimits',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'tableMaximum', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(2, _omitFieldNames ? '' : 'ceiling', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(3, _omitFieldNames ? '' : 'issued', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ChipLimits clone() => ChipLimits()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ChipLimits copyWith(void Function(ChipLimits) updates) =>
      super.copyWith((message) => updates(message as ChipLimits)) as ChipLimits;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ChipLimits create() => ChipLimits._();
  ChipLimits createEmptyInstance() => create();
  static $pb.PbList<ChipLimits> createRepeated() => $pb.PbList<ChipLimits>();
  @$core.pragma('dart2js:noInline')
  static ChipLimits getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ChipLimits>(create);
  static ChipLimits? _defaultInstance;

  /// The largest stack a host adjustment (grant or positive correction)
  /// or the default stack may set. Winnings are not capped by it.
  @$pb.TagNumber(1)
  $fixnum.Int64 get tableMaximum => $_getI64(0);
  @$pb.TagNumber(1)
  set tableMaximum($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasTableMaximum() => $_has(0);
  @$pb.TagNumber(1)
  void clearTableMaximum() => clearField(1);

  /// The most chips the table may issue in total.
  @$pb.TagNumber(2)
  $fixnum.Int64 get ceiling => $_getI64(1);
  @$pb.TagNumber(2)
  set ceiling($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCeiling() => $_has(1);
  @$pb.TagNumber(2)
  void clearCeiling() => clearField(2);

  /// The chips issued so far: every stack plus any chips committed to
  /// the hand in progress. A positive adjustment raises it by its
  /// amount and is refused when the result would pass `ceiling`.
  @$pb.TagNumber(3)
  $fixnum.Int64 get issued => $_getI64(2);
  @$pb.TagNumber(3)
  set issued($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasIssued() => $_has(2);
  @$pb.TagNumber(3)
  void clearIssued() => clearField(3);
}

/// One game's saved run scores: the outgoing run's per-member scores,
/// kept under its game when a switch leaves it (#84 `HistoryKeptOnSwitch`).
class SavedRunScore extends $pb.GeneratedMessage {
  factory SavedRunScore({
    $1.Game? game,
    $core.Iterable<$1.GameScore>? scores,
  }) {
    final $result = create();
    if (game != null) {
      $result.game = game;
    }
    if (scores != null) {
      $result.scores.addAll(scores);
    }
    return $result;
  }
  SavedRunScore._() : super();
  factory SavedRunScore.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SavedRunScore.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SavedRunScore',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<$1.Game>(1, _omitFieldNames ? '' : 'game', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Game.GAME_UNSPECIFIED,
        valueOf: $1.Game.valueOf,
        enumValues: $1.Game.values)
    ..pc<$1.GameScore>(2, _omitFieldNames ? '' : 'scores', $pb.PbFieldType.PM,
        subBuilder: $1.GameScore.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SavedRunScore clone() => SavedRunScore()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SavedRunScore copyWith(void Function(SavedRunScore) updates) =>
      super.copyWith((message) => updates(message as SavedRunScore))
          as SavedRunScore;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SavedRunScore create() => SavedRunScore._();
  SavedRunScore createEmptyInstance() => create();
  static $pb.PbList<SavedRunScore> createRepeated() =>
      $pb.PbList<SavedRunScore>();
  @$core.pragma('dart2js:noInline')
  static SavedRunScore getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SavedRunScore>(create);
  static SavedRunScore? _defaultInstance;

  /// The game whose run these scores belong to.
  @$pb.TagNumber(1)
  $1.Game get game => $_getN(0);
  @$pb.TagNumber(1)
  set game($1.Game v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasGame() => $_has(0);
  @$pb.TagNumber(1)
  void clearGame() => clearField(1);

  /// The saved run's scores, grouped as `game_scores` groups them
  /// (teamed seats share one entry).
  @$pb.TagNumber(2)
  $core.List<$1.GameScore> get scores => $_getList(1);
}

/// One member of a session, as seen by the viewer.
class MemberView extends $pb.GeneratedMessage {
  factory MemberView({
    $core.String? memberId,
    $core.String? displayName,
    $core.int? seatNumber,
    $fixnum.Int64? stack,
    $core.bool? ready,
    $core.bool? away,
    $core.bool? blockedByViewer,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (displayName != null) {
      $result.displayName = displayName;
    }
    if (seatNumber != null) {
      $result.seatNumber = seatNumber;
    }
    if (stack != null) {
      $result.stack = stack;
    }
    if (ready != null) {
      $result.ready = ready;
    }
    if (away != null) {
      $result.away = away;
    }
    if (blockedByViewer != null) {
      $result.blockedByViewer = blockedByViewer;
    }
    return $result;
  }
  MemberView._() : super();
  factory MemberView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory MemberView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'MemberView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..aOS(2, _omitFieldNames ? '' : 'displayName')
    ..a<$core.int>(3, _omitFieldNames ? '' : 'seatNumber', $pb.PbFieldType.OU3)
    ..a<$fixnum.Int64>(4, _omitFieldNames ? '' : 'stack', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOB(5, _omitFieldNames ? '' : 'ready')
    ..aOB(6, _omitFieldNames ? '' : 'away')
    ..aOB(7, _omitFieldNames ? '' : 'blockedByViewer')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  MemberView clone() => MemberView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  MemberView copyWith(void Function(MemberView) updates) =>
      super.copyWith((message) => updates(message as MemberView)) as MemberView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static MemberView create() => MemberView._();
  MemberView createEmptyInstance() => create();
  static $pb.PbList<MemberView> createRepeated() => $pb.PbList<MemberView>();
  @$core.pragma('dart2js:noInline')
  static MemberView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<MemberView>(create);
  static MemberView? _defaultInstance;

  /// The member's identifier.
  @$pb.TagNumber(1)
  $core.String get memberId => $_getSZ(0);
  @$pb.TagNumber(1)
  set memberId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasMemberId() => $_has(0);
  @$pb.TagNumber(1)
  void clearMemberId() => clearField(1);

  /// The member's display name.
  @$pb.TagNumber(2)
  $core.String get displayName => $_getSZ(1);
  @$pb.TagNumber(2)
  set displayName($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasDisplayName() => $_has(1);
  @$pb.TagNumber(2)
  void clearDisplayName() => clearField(2);

  /// The member's seat number, when seated.
  @$pb.TagNumber(3)
  $core.int get seatNumber => $_getIZ(2);
  @$pb.TagNumber(3)
  set seatNumber($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasSeatNumber() => $_has(2);
  @$pb.TagNumber(3)
  void clearSeatNumber() => clearField(3);

  /// The member's chip stack.
  @$pb.TagNumber(4)
  $fixnum.Int64 get stack => $_getI64(3);
  @$pb.TagNumber(4)
  set stack($fixnum.Int64 v) {
    $_setInt64(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasStack() => $_has(3);
  @$pb.TagNumber(4)
  void clearStack() => clearField(4);

  /// Whether the member is ready to play.
  @$pb.TagNumber(5)
  $core.bool get ready => $_getBF(4);
  @$pb.TagNumber(5)
  set ready($core.bool v) {
    $_setBool(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasReady() => $_has(4);
  @$pb.TagNumber(5)
  void clearReady() => clearField(5);

  /// Whether the member is Away: no authenticated activity for 60 seconds
  /// (#75, spec/Presence.tla). Away drives leadership and the seating
  /// connected-rail check (#87), but never retires, seats or unseats
  /// anyone, and any authenticated activity clears it at once. Clients
  /// show the dotted-ring Away seat tag.
  @$pb.TagNumber(6)
  $core.bool get away => $_getBF(5);
  @$pb.TagNumber(6)
  set away($core.bool v) {
    $_setBool(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasAway() => $_has(5);
  @$pb.TagNumber(6)
  void clearAway() => clearField(6);

  /// Whether the viewer has blocked this member (#71). Only the viewer's
  /// own blocks are shown; whether this member blocked the viewer is
  /// never revealed.
  @$pb.TagNumber(7)
  $core.bool get blockedByViewer => $_getBF(6);
  @$pb.TagNumber(7)
  set blockedByViewer($core.bool v) {
    $_setBool(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasBlockedByViewer() => $_has(6);
  @$pb.TagNumber(7)
  void clearBlockedByViewer() => clearField(7);
}

/// The view of the hand in progress, as seen by the requesting member.
/// Other members' hidden cards are omitted; only the viewer's own cards
/// appear in `own_cards`.
class HandView extends $pb.GeneratedMessage {
  factory HandView({
    $core.String? handId,
    GameRules? rules,
    $core.String? stage,
    $core.String? actingMemberId,
    $core.Iterable<$1.Card>? ownCards,
    $core.Iterable<$1.Card>? board,
    $core.Iterable<$1.PlayedCards>? currentPlay,
    $core.Iterable<LegalAction>? legalActions,
    $core.Iterable<$2.Pot>? pots,
    $core.List<$core.int>? shuffleCommitment,
    $core.Iterable<$1.MemberAmount>? streetCommitments,
    $core.Iterable<$1.GameScore>? scores,
    $core.String? gameRunId,
    $fixnum.Int64? turnDeadlineUnixMs,
    $core.Iterable<$core.String>? foldedMemberIds,
    $core.Iterable<$1.MemberAmount>? handContributions,
    $core.int? actingSeatNumber,
  }) {
    final $result = create();
    if (handId != null) {
      $result.handId = handId;
    }
    if (rules != null) {
      $result.rules = rules;
    }
    if (stage != null) {
      $result.stage = stage;
    }
    if (actingMemberId != null) {
      $result.actingMemberId = actingMemberId;
    }
    if (ownCards != null) {
      $result.ownCards.addAll(ownCards);
    }
    if (board != null) {
      $result.board.addAll(board);
    }
    if (currentPlay != null) {
      $result.currentPlay.addAll(currentPlay);
    }
    if (legalActions != null) {
      $result.legalActions.addAll(legalActions);
    }
    if (pots != null) {
      $result.pots.addAll(pots);
    }
    if (shuffleCommitment != null) {
      $result.shuffleCommitment = shuffleCommitment;
    }
    if (streetCommitments != null) {
      $result.streetCommitments.addAll(streetCommitments);
    }
    if (scores != null) {
      $result.scores.addAll(scores);
    }
    if (gameRunId != null) {
      $result.gameRunId = gameRunId;
    }
    if (turnDeadlineUnixMs != null) {
      $result.turnDeadlineUnixMs = turnDeadlineUnixMs;
    }
    if (foldedMemberIds != null) {
      $result.foldedMemberIds.addAll(foldedMemberIds);
    }
    if (handContributions != null) {
      $result.handContributions.addAll(handContributions);
    }
    if (actingSeatNumber != null) {
      $result.actingSeatNumber = actingSeatNumber;
    }
    return $result;
  }
  HandView._() : super();
  factory HandView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HandView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HandView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'handId')
    ..aOM<GameRules>(2, _omitFieldNames ? '' : 'rules',
        subBuilder: GameRules.create)
    ..aOS(3, _omitFieldNames ? '' : 'stage')
    ..aOS(4, _omitFieldNames ? '' : 'actingMemberId')
    ..pc<$1.Card>(5, _omitFieldNames ? '' : 'ownCards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..pc<$1.Card>(6, _omitFieldNames ? '' : 'board', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..pc<$1.PlayedCards>(
        7, _omitFieldNames ? '' : 'currentPlay', $pb.PbFieldType.PM,
        subBuilder: $1.PlayedCards.create)
    ..pc<LegalAction>(
        8, _omitFieldNames ? '' : 'legalActions', $pb.PbFieldType.PM,
        subBuilder: LegalAction.create)
    ..pc<$2.Pot>(9, _omitFieldNames ? '' : 'pots', $pb.PbFieldType.PM,
        subBuilder: $2.Pot.create)
    ..a<$core.List<$core.int>>(
        10, _omitFieldNames ? '' : 'shuffleCommitment', $pb.PbFieldType.OY)
    ..pc<$1.MemberAmount>(
        11, _omitFieldNames ? '' : 'streetCommitments', $pb.PbFieldType.PM,
        subBuilder: $1.MemberAmount.create)
    ..pc<$1.GameScore>(12, _omitFieldNames ? '' : 'scores', $pb.PbFieldType.PM,
        subBuilder: $1.GameScore.create)
    ..aOS(13, _omitFieldNames ? '' : 'gameRunId')
    ..a<$fixnum.Int64>(
        14, _omitFieldNames ? '' : 'turnDeadlineUnixMs', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..pPS(15, _omitFieldNames ? '' : 'foldedMemberIds')
    ..pc<$1.MemberAmount>(
        16, _omitFieldNames ? '' : 'handContributions', $pb.PbFieldType.PM,
        subBuilder: $1.MemberAmount.create)
    ..a<$core.int>(
        17, _omitFieldNames ? '' : 'actingSeatNumber', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HandView clone() => HandView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HandView copyWith(void Function(HandView) updates) =>
      super.copyWith((message) => updates(message as HandView)) as HandView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HandView create() => HandView._();
  HandView createEmptyInstance() => create();
  static $pb.PbList<HandView> createRepeated() => $pb.PbList<HandView>();
  @$core.pragma('dart2js:noInline')
  static HandView getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<HandView>(create);
  static HandView? _defaultInstance;

  /// The hand's identifier.
  @$pb.TagNumber(1)
  $core.String get handId => $_getSZ(0);
  @$pb.TagNumber(1)
  set handId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasHandId() => $_has(0);
  @$pb.TagNumber(1)
  void clearHandId() => clearField(1);

  /// The rules of this hand.
  @$pb.TagNumber(2)
  GameRules get rules => $_getN(1);
  @$pb.TagNumber(2)
  set rules(GameRules v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasRules() => $_has(1);
  @$pb.TagNumber(2)
  void clearRules() => clearField(2);
  @$pb.TagNumber(2)
  GameRules ensureRules() => $_ensure(1);

  /// Documented per rule version, e.g. preflop, flop, turn, river.
  @$pb.TagNumber(3)
  $core.String get stage => $_getSZ(2);
  @$pb.TagNumber(3)
  set stage($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasStage() => $_has(2);
  @$pb.TagNumber(3)
  void clearStage() => clearField(3);

  /// The member whose turn it is to act, when a member is to act.
  @$pb.TagNumber(4)
  $core.String get actingMemberId => $_getSZ(3);
  @$pb.TagNumber(4)
  set actingMemberId($core.String v) {
    $_setString(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasActingMemberId() => $_has(3);
  @$pb.TagNumber(4)
  void clearActingMemberId() => clearField(4);

  /// The viewer's own cards.
  @$pb.TagNumber(5)
  $core.List<$1.Card> get ownCards => $_getList(4);

  /// The shared board cards, when the game has a board.
  @$pb.TagNumber(6)
  $core.List<$1.Card> get board => $_getList(5);

  /// The cards currently played on the table, per member.
  @$pb.TagNumber(7)
  $core.List<$1.PlayedCards> get currentPlay => $_getList(6);

  /// The actions the acting member may legally take now.
  @$pb.TagNumber(8)
  $core.List<LegalAction> get legalActions => $_getList(7);

  /// The pots in play, including side pots.
  @$pb.TagNumber(9)
  $core.List<$2.Pot> get pots => $_getList(8);

  /// Commitment to the shuffle for this hand, for later verification.
  @$pb.TagNumber(10)
  $core.List<$core.int> get shuffleCommitment => $_getN(9);
  @$pb.TagNumber(10)
  set shuffleCommitment($core.List<$core.int> v) {
    $_setBytes(9, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasShuffleCommitment() => $_has(9);
  @$pb.TagNumber(10)
  void clearShuffleCommitment() => clearField(10);

  /// Current-street commitments by member, including paid blinds.
  @$pb.TagNumber(11)
  $core.List<$1.MemberAmount> get streetCommitments => $_getList(10);

  /// Scores for this hand, shared by the members listed in each score.
  @$pb.TagNumber(12)
  $core.List<$1.GameScore> get scores => $_getList(11);

  /// The identifier of the game run this hand belongs to.
  @$pb.TagNumber(13)
  $core.String get gameRunId => $_getSZ(12);
  @$pb.TagNumber(13)
  set gameRunId($core.String v) {
    $_setString(12, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasGameRunId() => $_has(12);
  @$pb.TagNumber(13)
  void clearGameRunId() => clearField(13);

  /// Unix-millisecond deadline for the acting member's turn, when the host
  /// has set a turn timer (#231). Absent when no turn timer is running; the
  /// table screen shows the optional turn timer only when present. Live
  /// population awaits the host timer (#75): the service leaves it absent
  /// until a deadline source exists, so clients must treat absence as "no
  /// timer", never as an expired turn.
  @$pb.TagNumber(14)
  $fixnum.Int64 get turnDeadlineUnixMs => $_getI64(13);
  @$pb.TagNumber(14)
  set turnDeadlineUnixMs($fixnum.Int64 v) {
    $_setInt64(13, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasTurnDeadlineUnixMs() => $_has(13);
  @$pb.TagNumber(14)
  void clearTurnDeadlineUnixMs() => clearField(14);

  /// Members who folded this hand, in seat order. Public: a fold is seen
  /// by the whole table. Empty for games without folding (#367).
  @$pb.TagNumber(15)
  $core.List<$core.String> get foldedMemberIds => $_getList(14);

  /// Each dealt-in member's total chips put in this hand so far, blinds
  /// included, while the hand is in play. Pots leave out any uncalled
  /// excess on the current street, so mid-street these can exceed the pot
  /// total by that excess until the street closes. Empty once the hand is
  /// complete (settled chips show in `pots`) and for games without chips
  /// (#367).
  @$pb.TagNumber(16)
  $core.List<$1.MemberAmount> get handContributions => $_getList(15);

  /// The table seat number (1-based, as in `MemberView.seat_number`
  /// and `SessionView.computer_seats`) of the player to act, when
  /// someone is to act. `acting_member_id` alone cannot name a
  /// computer seat: a computer holds no member, so clients could not
  /// tell which computer chip is to act (#1564). Absent when nobody
  /// is to act, and from a server that predates the field.
  @$pb.TagNumber(17)
  $core.int get actingSeatNumber => $_getIZ(16);
  @$pb.TagNumber(17)
  set actingSeatNumber($core.int v) {
    $_setUnsignedInt32(16, v);
  }

  @$pb.TagNumber(17)
  $core.bool hasActingSeatNumber() => $_has(16);
  @$pb.TagNumber(17)
  void clearActingSeatNumber() => clearField(17);
}

enum LegalAction_Action {
  playCards,
  passCards,
  passTurn,
  chooseTrump,
  discard,
  check_6,
  call,
  wager,
  fold,
  allIn,
  notSet
}

/// One action the acting member may take. Exactly one field is set.
class LegalAction extends $pb.GeneratedMessage {
  factory LegalAction({
    $1.CardSelection? playCards,
    $1.CardSelection? passCards,
    $1.Empty? passTurn,
    $5.TrumpOptions? chooseTrump,
    $1.CardSelection? discard,
    $1.Empty? check_6,
    $2.CallOption? call,
    $2.WagerOption? wager,
    $1.Empty? fold,
    $2.AllInOption? allIn,
  }) {
    final $result = create();
    if (playCards != null) {
      $result.playCards = playCards;
    }
    if (passCards != null) {
      $result.passCards = passCards;
    }
    if (passTurn != null) {
      $result.passTurn = passTurn;
    }
    if (chooseTrump != null) {
      $result.chooseTrump = chooseTrump;
    }
    if (discard != null) {
      $result.discard = discard;
    }
    if (check_6 != null) {
      $result.check_6 = check_6;
    }
    if (call != null) {
      $result.call = call;
    }
    if (wager != null) {
      $result.wager = wager;
    }
    if (fold != null) {
      $result.fold = fold;
    }
    if (allIn != null) {
      $result.allIn = allIn;
    }
    return $result;
  }
  LegalAction._() : super();
  factory LegalAction.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory LegalAction.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, LegalAction_Action>
      _LegalAction_ActionByTag = {
    1: LegalAction_Action.playCards,
    2: LegalAction_Action.passCards,
    3: LegalAction_Action.passTurn,
    4: LegalAction_Action.chooseTrump,
    5: LegalAction_Action.discard,
    6: LegalAction_Action.check_6,
    7: LegalAction_Action.call,
    8: LegalAction_Action.wager,
    9: LegalAction_Action.fold,
    10: LegalAction_Action.allIn,
    0: LegalAction_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'LegalAction',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    ..aOM<$1.CardSelection>(1, _omitFieldNames ? '' : 'playCards',
        subBuilder: $1.CardSelection.create)
    ..aOM<$1.CardSelection>(2, _omitFieldNames ? '' : 'passCards',
        subBuilder: $1.CardSelection.create)
    ..aOM<$1.Empty>(3, _omitFieldNames ? '' : 'passTurn',
        subBuilder: $1.Empty.create)
    ..aOM<$5.TrumpOptions>(4, _omitFieldNames ? '' : 'chooseTrump',
        subBuilder: $5.TrumpOptions.create)
    ..aOM<$1.CardSelection>(5, _omitFieldNames ? '' : 'discard',
        subBuilder: $1.CardSelection.create)
    ..aOM<$1.Empty>(6, _omitFieldNames ? '' : 'check',
        subBuilder: $1.Empty.create)
    ..aOM<$2.CallOption>(7, _omitFieldNames ? '' : 'call',
        subBuilder: $2.CallOption.create)
    ..aOM<$2.WagerOption>(8, _omitFieldNames ? '' : 'wager',
        subBuilder: $2.WagerOption.create)
    ..aOM<$1.Empty>(9, _omitFieldNames ? '' : 'fold',
        subBuilder: $1.Empty.create)
    ..aOM<$2.AllInOption>(10, _omitFieldNames ? '' : 'allIn',
        subBuilder: $2.AllInOption.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  LegalAction clone() => LegalAction()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  LegalAction copyWith(void Function(LegalAction) updates) =>
      super.copyWith((message) => updates(message as LegalAction))
          as LegalAction;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static LegalAction create() => LegalAction._();
  LegalAction createEmptyInstance() => create();
  static $pb.PbList<LegalAction> createRepeated() => $pb.PbList<LegalAction>();
  @$core.pragma('dart2js:noInline')
  static LegalAction getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<LegalAction>(create);
  static LegalAction? _defaultInstance;

  LegalAction_Action whichAction() =>
      _LegalAction_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Play cards from hand (card games).
  @$pb.TagNumber(1)
  $1.CardSelection get playCards => $_getN(0);
  @$pb.TagNumber(1)
  set playCards($1.CardSelection v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPlayCards() => $_has(0);
  @$pb.TagNumber(1)
  void clearPlayCards() => clearField(1);
  @$pb.TagNumber(1)
  $1.CardSelection ensurePlayCards() => $_ensure(0);

  /// Pass cards to another player (Hearts).
  @$pb.TagNumber(2)
  $1.CardSelection get passCards => $_getN(1);
  @$pb.TagNumber(2)
  set passCards($1.CardSelection v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPassCards() => $_has(1);
  @$pb.TagNumber(2)
  void clearPassCards() => clearField(2);
  @$pb.TagNumber(2)
  $1.CardSelection ensurePassCards() => $_ensure(1);

  /// Pass the turn without playing (Big Two).
  @$pb.TagNumber(3)
  $1.Empty get passTurn => $_getN(2);
  @$pb.TagNumber(3)
  set passTurn($1.Empty v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPassTurn() => $_has(2);
  @$pb.TagNumber(3)
  void clearPassTurn() => clearField(3);
  @$pb.TagNumber(3)
  $1.Empty ensurePassTurn() => $_ensure(2);

  /// Choose the trump suit (Euchre).
  @$pb.TagNumber(4)
  $5.TrumpOptions get chooseTrump => $_getN(3);
  @$pb.TagNumber(4)
  set chooseTrump($5.TrumpOptions v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasChooseTrump() => $_has(3);
  @$pb.TagNumber(4)
  void clearChooseTrump() => clearField(4);
  @$pb.TagNumber(4)
  $5.TrumpOptions ensureChooseTrump() => $_ensure(3);

  /// Discard a card (Euchre dealer pickup).
  @$pb.TagNumber(5)
  $1.CardSelection get discard => $_getN(4);
  @$pb.TagNumber(5)
  set discard($1.CardSelection v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasDiscard() => $_has(4);
  @$pb.TagNumber(5)
  void clearDiscard() => clearField(5);
  @$pb.TagNumber(5)
  $1.CardSelection ensureDiscard() => $_ensure(4);

  /// Check (Hold'em).
  @$pb.TagNumber(6)
  $1.Empty get check_6 => $_getN(5);
  @$pb.TagNumber(6)
  set check_6($1.Empty v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasCheck_6() => $_has(5);
  @$pb.TagNumber(6)
  void clearCheck_6() => clearField(6);
  @$pb.TagNumber(6)
  $1.Empty ensureCheck_6() => $_ensure(5);

  /// Call the current wager (Hold'em).
  @$pb.TagNumber(7)
  $2.CallOption get call => $_getN(6);
  @$pb.TagNumber(7)
  set call($2.CallOption v) {
    setField(7, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasCall() => $_has(6);
  @$pb.TagNumber(7)
  void clearCall() => clearField(7);
  @$pb.TagNumber(7)
  $2.CallOption ensureCall() => $_ensure(6);

  /// Raise or bet (Hold'em).
  @$pb.TagNumber(8)
  $2.WagerOption get wager => $_getN(7);
  @$pb.TagNumber(8)
  set wager($2.WagerOption v) {
    setField(8, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasWager() => $_has(7);
  @$pb.TagNumber(8)
  void clearWager() => clearField(8);
  @$pb.TagNumber(8)
  $2.WagerOption ensureWager() => $_ensure(7);

  /// Fold (Hold'em).
  @$pb.TagNumber(9)
  $1.Empty get fold => $_getN(8);
  @$pb.TagNumber(9)
  set fold($1.Empty v) {
    setField(9, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasFold() => $_has(8);
  @$pb.TagNumber(9)
  void clearFold() => clearField(9);
  @$pb.TagNumber(9)
  $1.Empty ensureFold() => $_ensure(8);

  /// Go all in (Hold'em).
  @$pb.TagNumber(10)
  $2.AllInOption get allIn => $_getN(9);
  @$pb.TagNumber(10)
  set allIn($2.AllInOption v) {
    setField(10, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasAllIn() => $_has(9);
  @$pb.TagNumber(10)
  void clearAllIn() => clearField(10);
  @$pb.TagNumber(10)
  $2.AllInOption ensureAllIn() => $_ensure(9);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
