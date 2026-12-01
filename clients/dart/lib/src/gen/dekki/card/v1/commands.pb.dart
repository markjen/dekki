//
//  Generated code. Do not modify.
//  source: dekki/card/v1/commands.proto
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
import 'commands.pbenum.dart';
import 'common.pb.dart' as $1;
import 'euchre.pb.dart' as $5;
import 'hearts.pb.dart' as $3;
import 'holdem.pb.dart' as $2;
import 'table.pb.dart' as $6;

export 'commands.pbenum.dart';

enum ApplyCommandRequest_Command {
  selectGame,
  setSeat,
  setReady,
  startHand,
  adjustStack,
  act,
  rotateInvite,
  archive,
  setDefaultStack,
  restore,
  leaveSession,
  bulkAdjustStack,
  notSet
}

class ApplyCommandRequest extends $pb.GeneratedMessage {
  factory ApplyCommandRequest({
    $core.String? sessionId,
    $core.String? requestId,
    $fixnum.Int64? expectedStateVersion,
    $fixnum.Int64? authorityEpoch,
    $6.GameRules? selectGame,
    SeatChange? setSeat,
    SetReady? setReady,
    $1.Empty? startHand,
    AdjustStack? adjustStack,
    TurnCommand? act,
    $1.Empty? rotateInvite,
    $1.Empty? archive,
    $fixnum.Int64? setDefaultStack,
    $1.Empty? restore,
    $1.Empty? leaveSession,
    $fixnum.Int64? expectedTurnToken,
    BulkAdjustStack? bulkAdjustStack,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (requestId != null) {
      $result.requestId = requestId;
    }
    if (expectedStateVersion != null) {
      $result.expectedStateVersion = expectedStateVersion;
    }
    if (authorityEpoch != null) {
      $result.authorityEpoch = authorityEpoch;
    }
    if (selectGame != null) {
      $result.selectGame = selectGame;
    }
    if (setSeat != null) {
      $result.setSeat = setSeat;
    }
    if (setReady != null) {
      $result.setReady = setReady;
    }
    if (startHand != null) {
      $result.startHand = startHand;
    }
    if (adjustStack != null) {
      $result.adjustStack = adjustStack;
    }
    if (act != null) {
      $result.act = act;
    }
    if (rotateInvite != null) {
      $result.rotateInvite = rotateInvite;
    }
    if (archive != null) {
      $result.archive = archive;
    }
    if (setDefaultStack != null) {
      $result.setDefaultStack = setDefaultStack;
    }
    if (restore != null) {
      $result.restore = restore;
    }
    if (leaveSession != null) {
      $result.leaveSession = leaveSession;
    }
    if (expectedTurnToken != null) {
      $result.expectedTurnToken = expectedTurnToken;
    }
    if (bulkAdjustStack != null) {
      $result.bulkAdjustStack = bulkAdjustStack;
    }
    return $result;
  }
  ApplyCommandRequest._() : super();
  factory ApplyCommandRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ApplyCommandRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, ApplyCommandRequest_Command>
      _ApplyCommandRequest_CommandByTag = {
    5: ApplyCommandRequest_Command.selectGame,
    6: ApplyCommandRequest_Command.setSeat,
    7: ApplyCommandRequest_Command.setReady,
    8: ApplyCommandRequest_Command.startHand,
    9: ApplyCommandRequest_Command.adjustStack,
    10: ApplyCommandRequest_Command.act,
    11: ApplyCommandRequest_Command.rotateInvite,
    12: ApplyCommandRequest_Command.archive,
    13: ApplyCommandRequest_Command.setDefaultStack,
    14: ApplyCommandRequest_Command.restore,
    15: ApplyCommandRequest_Command.leaveSession,
    17: ApplyCommandRequest_Command.bulkAdjustStack,
    0: ApplyCommandRequest_Command.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ApplyCommandRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17])
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'requestId')
    ..a<$fixnum.Int64>(
        3, _omitFieldNames ? '' : 'expectedStateVersion', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        4, _omitFieldNames ? '' : 'authorityEpoch', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$6.GameRules>(5, _omitFieldNames ? '' : 'selectGame',
        subBuilder: $6.GameRules.create)
    ..aOM<SeatChange>(6, _omitFieldNames ? '' : 'setSeat',
        subBuilder: SeatChange.create)
    ..aOM<SetReady>(7, _omitFieldNames ? '' : 'setReady',
        subBuilder: SetReady.create)
    ..aOM<$1.Empty>(8, _omitFieldNames ? '' : 'startHand',
        subBuilder: $1.Empty.create)
    ..aOM<AdjustStack>(9, _omitFieldNames ? '' : 'adjustStack',
        subBuilder: AdjustStack.create)
    ..aOM<TurnCommand>(10, _omitFieldNames ? '' : 'act',
        subBuilder: TurnCommand.create)
    ..aOM<$1.Empty>(11, _omitFieldNames ? '' : 'rotateInvite',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(12, _omitFieldNames ? '' : 'archive',
        subBuilder: $1.Empty.create)
    ..a<$fixnum.Int64>(
        13, _omitFieldNames ? '' : 'setDefaultStack', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$1.Empty>(14, _omitFieldNames ? '' : 'restore',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(15, _omitFieldNames ? '' : 'leaveSession',
        subBuilder: $1.Empty.create)
    ..a<$fixnum.Int64>(
        16, _omitFieldNames ? '' : 'expectedTurnToken', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<BulkAdjustStack>(17, _omitFieldNames ? '' : 'bulkAdjustStack',
        subBuilder: BulkAdjustStack.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ApplyCommandRequest clone() => ApplyCommandRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ApplyCommandRequest copyWith(void Function(ApplyCommandRequest) updates) =>
      super.copyWith((message) => updates(message as ApplyCommandRequest))
          as ApplyCommandRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ApplyCommandRequest create() => ApplyCommandRequest._();
  ApplyCommandRequest createEmptyInstance() => create();
  static $pb.PbList<ApplyCommandRequest> createRepeated() =>
      $pb.PbList<ApplyCommandRequest>();
  @$core.pragma('dart2js:noInline')
  static ApplyCommandRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ApplyCommandRequest>(create);
  static ApplyCommandRequest? _defaultInstance;

  ApplyCommandRequest_Command whichCommand() =>
      _ApplyCommandRequest_CommandByTag[$_whichOneof(0)]!;
  void clearCommand() => clearField($_whichOneof(0));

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

  @$pb.TagNumber(3)
  $fixnum.Int64 get expectedStateVersion => $_getI64(2);
  @$pb.TagNumber(3)
  set expectedStateVersion($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasExpectedStateVersion() => $_has(2);
  @$pb.TagNumber(3)
  void clearExpectedStateVersion() => clearField(3);

  @$pb.TagNumber(4)
  $fixnum.Int64 get authorityEpoch => $_getI64(3);
  @$pb.TagNumber(4)
  set authorityEpoch($fixnum.Int64 v) {
    $_setInt64(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasAuthorityEpoch() => $_has(3);
  @$pb.TagNumber(4)
  void clearAuthorityEpoch() => clearField(4);

  /// Starts a new run, including when selecting the same version again.
  @$pb.TagNumber(5)
  $6.GameRules get selectGame => $_getN(4);
  @$pb.TagNumber(5)
  set selectGame($6.GameRules v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasSelectGame() => $_has(4);
  @$pb.TagNumber(5)
  void clearSelectGame() => clearField(5);
  @$pb.TagNumber(5)
  $6.GameRules ensureSelectGame() => $_ensure(4);

  @$pb.TagNumber(6)
  SeatChange get setSeat => $_getN(5);
  @$pb.TagNumber(6)
  set setSeat(SeatChange v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasSetSeat() => $_has(5);
  @$pb.TagNumber(6)
  void clearSetSeat() => clearField(6);
  @$pb.TagNumber(6)
  SeatChange ensureSetSeat() => $_ensure(5);

  @$pb.TagNumber(7)
  SetReady get setReady => $_getN(6);
  @$pb.TagNumber(7)
  set setReady(SetReady v) {
    setField(7, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasSetReady() => $_has(6);
  @$pb.TagNumber(7)
  void clearSetReady() => clearField(7);
  @$pb.TagNumber(7)
  SetReady ensureSetReady() => $_ensure(6);

  @$pb.TagNumber(8)
  $1.Empty get startHand => $_getN(7);
  @$pb.TagNumber(8)
  set startHand($1.Empty v) {
    setField(8, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasStartHand() => $_has(7);
  @$pb.TagNumber(8)
  void clearStartHand() => clearField(8);
  @$pb.TagNumber(8)
  $1.Empty ensureStartHand() => $_ensure(7);

  @$pb.TagNumber(9)
  AdjustStack get adjustStack => $_getN(8);
  @$pb.TagNumber(9)
  set adjustStack(AdjustStack v) {
    setField(9, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasAdjustStack() => $_has(8);
  @$pb.TagNumber(9)
  void clearAdjustStack() => clearField(9);
  @$pb.TagNumber(9)
  AdjustStack ensureAdjustStack() => $_ensure(8);

  @$pb.TagNumber(10)
  TurnCommand get act => $_getN(9);
  @$pb.TagNumber(10)
  set act(TurnCommand v) {
    setField(10, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasAct() => $_has(9);
  @$pb.TagNumber(10)
  void clearAct() => clearField(10);
  @$pb.TagNumber(10)
  TurnCommand ensureAct() => $_ensure(9);

  @$pb.TagNumber(11)
  $1.Empty get rotateInvite => $_getN(10);
  @$pb.TagNumber(11)
  set rotateInvite($1.Empty v) {
    setField(11, v);
  }

  @$pb.TagNumber(11)
  $core.bool hasRotateInvite() => $_has(10);
  @$pb.TagNumber(11)
  void clearRotateInvite() => clearField(11);
  @$pb.TagNumber(11)
  $1.Empty ensureRotateInvite() => $_ensure(10);

  @$pb.TagNumber(12)
  $1.Empty get archive => $_getN(11);
  @$pb.TagNumber(12)
  set archive($1.Empty v) {
    setField(12, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasArchive() => $_has(11);
  @$pb.TagNumber(12)
  void clearArchive() => clearField(12);
  @$pb.TagNumber(12)
  $1.Empty ensureArchive() => $_ensure(11);

  @$pb.TagNumber(13)
  $fixnum.Int64 get setDefaultStack => $_getI64(12);
  @$pb.TagNumber(13)
  set setDefaultStack($fixnum.Int64 v) {
    $_setInt64(12, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasSetDefaultStack() => $_has(12);
  @$pb.TagNumber(13)
  void clearSetDefaultStack() => clearField(13);

  @$pb.TagNumber(14)
  $1.Empty get restore => $_getN(13);
  @$pb.TagNumber(14)
  set restore($1.Empty v) {
    setField(14, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasRestore() => $_has(13);
  @$pb.TagNumber(14)
  void clearRestore() => clearField(14);
  @$pb.TagNumber(14)
  $1.Empty ensureRestore() => $_ensure(13);

  @$pb.TagNumber(15)
  $1.Empty get leaveSession => $_getN(14);
  @$pb.TagNumber(15)
  set leaveSession($1.Empty v) {
    setField(15, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasLeaveSession() => $_has(14);
  @$pb.TagNumber(15)
  void clearLeaveSession() => clearField(15);
  @$pb.TagNumber(15)
  $1.Empty ensureLeaveSession() => $_ensure(14);

  /// Expected turn token for system timeout actions (see architecture);
  /// 0 means no turn-token check applies. Turn tokens are per-hand
  /// sequence numbers starting at 1, so a real turn token is never 0.
  @$pb.TagNumber(16)
  $fixnum.Int64 get expectedTurnToken => $_getI64(15);
  @$pb.TagNumber(16)
  set expectedTurnToken($fixnum.Int64 v) {
    $_setInt64(15, v);
  }

  @$pb.TagNumber(16)
  $core.bool hasExpectedTurnToken() => $_has(15);
  @$pb.TagNumber(16)
  void clearExpectedTurnToken() => clearField(16);

  @$pb.TagNumber(17)
  BulkAdjustStack get bulkAdjustStack => $_getN(16);
  @$pb.TagNumber(17)
  set bulkAdjustStack(BulkAdjustStack v) {
    setField(17, v);
  }

  @$pb.TagNumber(17)
  $core.bool hasBulkAdjustStack() => $_has(16);
  @$pb.TagNumber(17)
  void clearBulkAdjustStack() => clearField(17);
  @$pb.TagNumber(17)
  BulkAdjustStack ensureBulkAdjustStack() => $_ensure(16);
}

class SeatChange extends $pb.GeneratedMessage {
  factory SeatChange({
    $core.String? memberId,
    $core.int? seatNumber,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (seatNumber != null) {
      $result.seatNumber = seatNumber;
    }
    return $result;
  }
  SeatChange._() : super();
  factory SeatChange.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SeatChange.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SeatChange',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..a<$core.int>(2, _omitFieldNames ? '' : 'seatNumber', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SeatChange clone() => SeatChange()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SeatChange copyWith(void Function(SeatChange) updates) =>
      super.copyWith((message) => updates(message as SeatChange)) as SeatChange;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SeatChange create() => SeatChange._();
  SeatChange createEmptyInstance() => create();
  static $pb.PbList<SeatChange> createRepeated() => $pb.PbList<SeatChange>();
  @$core.pragma('dart2js:noInline')
  static SeatChange getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SeatChange>(create);
  static SeatChange? _defaultInstance;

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

  /// Omission moves the member to the rail.
  @$pb.TagNumber(2)
  $core.int get seatNumber => $_getIZ(1);
  @$pb.TagNumber(2)
  set seatNumber($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSeatNumber() => $_has(1);
  @$pb.TagNumber(2)
  void clearSeatNumber() => clearField(2);
}

class SetReady extends $pb.GeneratedMessage {
  factory SetReady({
    $core.bool? ready,
  }) {
    final $result = create();
    if (ready != null) {
      $result.ready = ready;
    }
    return $result;
  }
  SetReady._() : super();
  factory SetReady.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SetReady.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SetReady',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'ready')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SetReady clone() => SetReady()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SetReady copyWith(void Function(SetReady) updates) =>
      super.copyWith((message) => updates(message as SetReady)) as SetReady;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SetReady create() => SetReady._();
  SetReady createEmptyInstance() => create();
  static $pb.PbList<SetReady> createRepeated() => $pb.PbList<SetReady>();
  @$core.pragma('dart2js:noInline')
  static SetReady getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<SetReady>(create);
  static SetReady? _defaultInstance;

  @$pb.TagNumber(1)
  $core.bool get ready => $_getBF(0);
  @$pb.TagNumber(1)
  set ready($core.bool v) {
    $_setBool(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasReady() => $_has(0);
  @$pb.TagNumber(1)
  void clearReady() => clearField(1);
}

class AdjustStack extends $pb.GeneratedMessage {
  factory AdjustStack({
    $core.String? memberId,
    $fixnum.Int64? delta,
    $core.String? reason,
    AdjustKind? kind,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (delta != null) {
      $result.delta = delta;
    }
    if (reason != null) {
      $result.reason = reason;
    }
    if (kind != null) {
      $result.kind = kind;
    }
    return $result;
  }
  AdjustStack._() : super();
  factory AdjustStack.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory AdjustStack.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'AdjustStack',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..a<$fixnum.Int64>(2, _omitFieldNames ? '' : 'delta', $pb.PbFieldType.OS6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOS(3, _omitFieldNames ? '' : 'reason')
    ..e<AdjustKind>(4, _omitFieldNames ? '' : 'kind', $pb.PbFieldType.OE,
        defaultOrMaker: AdjustKind.ADJUST_KIND_UNSPECIFIED,
        valueOf: AdjustKind.valueOf,
        enumValues: AdjustKind.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  AdjustStack clone() => AdjustStack()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  AdjustStack copyWith(void Function(AdjustStack) updates) =>
      super.copyWith((message) => updates(message as AdjustStack))
          as AdjustStack;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static AdjustStack create() => AdjustStack._();
  AdjustStack createEmptyInstance() => create();
  static $pb.PbList<AdjustStack> createRepeated() => $pb.PbList<AdjustStack>();
  @$core.pragma('dart2js:noInline')
  static AdjustStack getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<AdjustStack>(create);
  static AdjustStack? _defaultInstance;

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

  @$pb.TagNumber(2)
  $fixnum.Int64 get delta => $_getI64(1);
  @$pb.TagNumber(2)
  set delta($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasDelta() => $_has(1);
  @$pb.TagNumber(2)
  void clearDelta() => clearField(2);

  @$pb.TagNumber(3)
  $core.String get reason => $_getSZ(2);
  @$pb.TagNumber(3)
  set reason($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasReason() => $_has(2);
  @$pb.TagNumber(3)
  void clearReason() => clearField(3);

  /// The kind of adjustment; the sign of delta must match it. Required:
  /// ADJUST_KIND_UNSPECIFIED is refused.
  @$pb.TagNumber(4)
  AdjustKind get kind => $_getN(3);
  @$pb.TagNumber(4)
  set kind(AdjustKind v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasKind() => $_has(3);
  @$pb.TagNumber(4)
  void clearKind() => clearField(4);
}

/// Several adjustments in one command. The client presents the whole batch
/// for an explicit review step before submitting it; the engine applies the
/// batch atomically or refuses it as a whole. At most 100 adjustments per
/// batch: larger batches are refused INVALID_ARGUMENT, since each adjustment
/// is a ledger write in one commit and the commit store caps a transaction
/// at 500 writes.
class BulkAdjustStack extends $pb.GeneratedMessage {
  factory BulkAdjustStack({
    $core.Iterable<AdjustStack>? adjustments,
  }) {
    final $result = create();
    if (adjustments != null) {
      $result.adjustments.addAll(adjustments);
    }
    return $result;
  }
  BulkAdjustStack._() : super();
  factory BulkAdjustStack.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BulkAdjustStack.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BulkAdjustStack',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<AdjustStack>(
        1, _omitFieldNames ? '' : 'adjustments', $pb.PbFieldType.PM,
        subBuilder: AdjustStack.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BulkAdjustStack clone() => BulkAdjustStack()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BulkAdjustStack copyWith(void Function(BulkAdjustStack) updates) =>
      super.copyWith((message) => updates(message as BulkAdjustStack))
          as BulkAdjustStack;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BulkAdjustStack create() => BulkAdjustStack._();
  BulkAdjustStack createEmptyInstance() => create();
  static $pb.PbList<BulkAdjustStack> createRepeated() =>
      $pb.PbList<BulkAdjustStack>();
  @$core.pragma('dart2js:noInline')
  static BulkAdjustStack getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BulkAdjustStack>(create);
  static BulkAdjustStack? _defaultInstance;

  @$pb.TagNumber(1)
  $core.List<AdjustStack> get adjustments => $_getList(0);
}

enum TurnCommand_Action {
  playCards,
  passCards,
  passTurn,
  chooseTrump,
  discard,
  check_7,
  call,
  wagerTo,
  fold,
  allIn,
  hearts,
  holdEm,
  bigTwo,
  euchre,
  notSet
}

class TurnCommand extends $pb.GeneratedMessage {
  factory TurnCommand({
    $core.String? handId,
    $1.CardList? playCards,
    $1.CardList? passCards,
    $1.Empty? passTurn,
    $5.TrumpChoice? chooseTrump,
    $1.Card? discard,
    $1.Empty? check_7,
    $1.Empty? call,
    $fixnum.Int64? wagerTo,
    $1.Empty? fold,
    $1.Empty? allIn,
    $3.HeartsCommand? hearts,
    $2.HoldEmCommand? holdEm,
    $4.BigTwoCommand? bigTwo,
    $5.EuchreCommand? euchre,
  }) {
    final $result = create();
    if (handId != null) {
      $result.handId = handId;
    }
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
    if (check_7 != null) {
      $result.check_7 = check_7;
    }
    if (call != null) {
      $result.call = call;
    }
    if (wagerTo != null) {
      $result.wagerTo = wagerTo;
    }
    if (fold != null) {
      $result.fold = fold;
    }
    if (allIn != null) {
      $result.allIn = allIn;
    }
    if (hearts != null) {
      $result.hearts = hearts;
    }
    if (holdEm != null) {
      $result.holdEm = holdEm;
    }
    if (bigTwo != null) {
      $result.bigTwo = bigTwo;
    }
    if (euchre != null) {
      $result.euchre = euchre;
    }
    return $result;
  }
  TurnCommand._() : super();
  factory TurnCommand.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory TurnCommand.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, TurnCommand_Action>
      _TurnCommand_ActionByTag = {
    2: TurnCommand_Action.playCards,
    3: TurnCommand_Action.passCards,
    4: TurnCommand_Action.passTurn,
    5: TurnCommand_Action.chooseTrump,
    6: TurnCommand_Action.discard,
    7: TurnCommand_Action.check_7,
    8: TurnCommand_Action.call,
    9: TurnCommand_Action.wagerTo,
    10: TurnCommand_Action.fold,
    11: TurnCommand_Action.allIn,
    12: TurnCommand_Action.hearts,
    13: TurnCommand_Action.holdEm,
    14: TurnCommand_Action.bigTwo,
    15: TurnCommand_Action.euchre,
    0: TurnCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'TurnCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
    ..aOS(1, _omitFieldNames ? '' : 'handId')
    ..aOM<$1.CardList>(2, _omitFieldNames ? '' : 'playCards',
        subBuilder: $1.CardList.create)
    ..aOM<$1.CardList>(3, _omitFieldNames ? '' : 'passCards',
        subBuilder: $1.CardList.create)
    ..aOM<$1.Empty>(4, _omitFieldNames ? '' : 'passTurn',
        subBuilder: $1.Empty.create)
    ..aOM<$5.TrumpChoice>(5, _omitFieldNames ? '' : 'chooseTrump',
        subBuilder: $5.TrumpChoice.create)
    ..aOM<$1.Card>(6, _omitFieldNames ? '' : 'discard',
        subBuilder: $1.Card.create)
    ..aOM<$1.Empty>(7, _omitFieldNames ? '' : 'check',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(8, _omitFieldNames ? '' : 'call',
        subBuilder: $1.Empty.create)
    ..a<$fixnum.Int64>(9, _omitFieldNames ? '' : 'wagerTo', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$1.Empty>(10, _omitFieldNames ? '' : 'fold',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(11, _omitFieldNames ? '' : 'allIn',
        subBuilder: $1.Empty.create)
    ..aOM<$3.HeartsCommand>(12, _omitFieldNames ? '' : 'hearts',
        subBuilder: $3.HeartsCommand.create)
    ..aOM<$2.HoldEmCommand>(13, _omitFieldNames ? '' : 'holdEm',
        subBuilder: $2.HoldEmCommand.create)
    ..aOM<$4.BigTwoCommand>(14, _omitFieldNames ? '' : 'bigTwo',
        subBuilder: $4.BigTwoCommand.create)
    ..aOM<$5.EuchreCommand>(15, _omitFieldNames ? '' : 'euchre',
        subBuilder: $5.EuchreCommand.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  TurnCommand clone() => TurnCommand()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  TurnCommand copyWith(void Function(TurnCommand) updates) =>
      super.copyWith((message) => updates(message as TurnCommand))
          as TurnCommand;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static TurnCommand create() => TurnCommand._();
  TurnCommand createEmptyInstance() => create();
  static $pb.PbList<TurnCommand> createRepeated() => $pb.PbList<TurnCommand>();
  @$core.pragma('dart2js:noInline')
  static TurnCommand getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<TurnCommand>(create);
  static TurnCommand? _defaultInstance;

  TurnCommand_Action whichAction() =>
      _TurnCommand_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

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

  @$pb.TagNumber(2)
  $1.CardList get playCards => $_getN(1);
  @$pb.TagNumber(2)
  set playCards($1.CardList v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPlayCards() => $_has(1);
  @$pb.TagNumber(2)
  void clearPlayCards() => clearField(2);
  @$pb.TagNumber(2)
  $1.CardList ensurePlayCards() => $_ensure(1);

  @$pb.TagNumber(3)
  $1.CardList get passCards => $_getN(2);
  @$pb.TagNumber(3)
  set passCards($1.CardList v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPassCards() => $_has(2);
  @$pb.TagNumber(3)
  void clearPassCards() => clearField(3);
  @$pb.TagNumber(3)
  $1.CardList ensurePassCards() => $_ensure(2);

  @$pb.TagNumber(4)
  $1.Empty get passTurn => $_getN(3);
  @$pb.TagNumber(4)
  set passTurn($1.Empty v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPassTurn() => $_has(3);
  @$pb.TagNumber(4)
  void clearPassTurn() => clearField(4);
  @$pb.TagNumber(4)
  $1.Empty ensurePassTurn() => $_ensure(3);

  @$pb.TagNumber(5)
  $5.TrumpChoice get chooseTrump => $_getN(4);
  @$pb.TagNumber(5)
  set chooseTrump($5.TrumpChoice v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasChooseTrump() => $_has(4);
  @$pb.TagNumber(5)
  void clearChooseTrump() => clearField(5);
  @$pb.TagNumber(5)
  $5.TrumpChoice ensureChooseTrump() => $_ensure(4);

  @$pb.TagNumber(6)
  $1.Card get discard => $_getN(5);
  @$pb.TagNumber(6)
  set discard($1.Card v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasDiscard() => $_has(5);
  @$pb.TagNumber(6)
  void clearDiscard() => clearField(6);
  @$pb.TagNumber(6)
  $1.Card ensureDiscard() => $_ensure(5);

  @$pb.TagNumber(7)
  $1.Empty get check_7 => $_getN(6);
  @$pb.TagNumber(7)
  set check_7($1.Empty v) {
    setField(7, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasCheck_7() => $_has(6);
  @$pb.TagNumber(7)
  void clearCheck_7() => clearField(7);
  @$pb.TagNumber(7)
  $1.Empty ensureCheck_7() => $_ensure(6);

  @$pb.TagNumber(8)
  $1.Empty get call => $_getN(7);
  @$pb.TagNumber(8)
  set call($1.Empty v) {
    setField(8, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasCall() => $_has(7);
  @$pb.TagNumber(8)
  void clearCall() => clearField(8);
  @$pb.TagNumber(8)
  $1.Empty ensureCall() => $_ensure(7);

  /// Total chips committed by this player on the current street.
  @$pb.TagNumber(9)
  $fixnum.Int64 get wagerTo => $_getI64(8);
  @$pb.TagNumber(9)
  set wagerTo($fixnum.Int64 v) {
    $_setInt64(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasWagerTo() => $_has(8);
  @$pb.TagNumber(9)
  void clearWagerTo() => clearField(9);

  @$pb.TagNumber(10)
  $1.Empty get fold => $_getN(9);
  @$pb.TagNumber(10)
  set fold($1.Empty v) {
    setField(10, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasFold() => $_has(9);
  @$pb.TagNumber(10)
  void clearFold() => clearField(10);
  @$pb.TagNumber(10)
  $1.Empty ensureFold() => $_ensure(9);

  @$pb.TagNumber(11)
  $1.Empty get allIn => $_getN(10);
  @$pb.TagNumber(11)
  set allIn($1.Empty v) {
    setField(11, v);
  }

  @$pb.TagNumber(11)
  $core.bool hasAllIn() => $_has(10);
  @$pb.TagNumber(11)
  void clearAllIn() => clearField(11);
  @$pb.TagNumber(11)
  $1.Empty ensureAllIn() => $_ensure(10);

  @$pb.TagNumber(12)
  $3.HeartsCommand get hearts => $_getN(11);
  @$pb.TagNumber(12)
  set hearts($3.HeartsCommand v) {
    setField(12, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasHearts() => $_has(11);
  @$pb.TagNumber(12)
  void clearHearts() => clearField(12);
  @$pb.TagNumber(12)
  $3.HeartsCommand ensureHearts() => $_ensure(11);

  @$pb.TagNumber(13)
  $2.HoldEmCommand get holdEm => $_getN(12);
  @$pb.TagNumber(13)
  set holdEm($2.HoldEmCommand v) {
    setField(13, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasHoldEm() => $_has(12);
  @$pb.TagNumber(13)
  void clearHoldEm() => clearField(13);
  @$pb.TagNumber(13)
  $2.HoldEmCommand ensureHoldEm() => $_ensure(12);

  @$pb.TagNumber(14)
  $4.BigTwoCommand get bigTwo => $_getN(13);
  @$pb.TagNumber(14)
  set bigTwo($4.BigTwoCommand v) {
    setField(14, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasBigTwo() => $_has(13);
  @$pb.TagNumber(14)
  void clearBigTwo() => clearField(14);
  @$pb.TagNumber(14)
  $4.BigTwoCommand ensureBigTwo() => $_ensure(13);

  @$pb.TagNumber(15)
  $5.EuchreCommand get euchre => $_getN(14);
  @$pb.TagNumber(15)
  set euchre($5.EuchreCommand v) {
    setField(15, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasEuchre() => $_has(14);
  @$pb.TagNumber(15)
  void clearEuchre() => clearField(15);
  @$pb.TagNumber(15)
  $5.EuchreCommand ensureEuchre() => $_ensure(14);
}

class ApplyCommandResponse extends $pb.GeneratedMessage {
  factory ApplyCommandResponse({
    $fixnum.Int64? committedStateVersion,
    $fixnum.Int64? committedEventCursor,
    $6.SessionView? session,
  }) {
    final $result = create();
    if (committedStateVersion != null) {
      $result.committedStateVersion = committedStateVersion;
    }
    if (committedEventCursor != null) {
      $result.committedEventCursor = committedEventCursor;
    }
    if (session != null) {
      $result.session = session;
    }
    return $result;
  }
  ApplyCommandResponse._() : super();
  factory ApplyCommandResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ApplyCommandResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ApplyCommandResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'committedStateVersion', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'committedEventCursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$6.SessionView>(3, _omitFieldNames ? '' : 'session',
        subBuilder: $6.SessionView.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ApplyCommandResponse clone() =>
      ApplyCommandResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ApplyCommandResponse copyWith(void Function(ApplyCommandResponse) updates) =>
      super.copyWith((message) => updates(message as ApplyCommandResponse))
          as ApplyCommandResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ApplyCommandResponse create() => ApplyCommandResponse._();
  ApplyCommandResponse createEmptyInstance() => create();
  static $pb.PbList<ApplyCommandResponse> createRepeated() =>
      $pb.PbList<ApplyCommandResponse>();
  @$core.pragma('dart2js:noInline')
  static ApplyCommandResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ApplyCommandResponse>(create);
  static ApplyCommandResponse? _defaultInstance;

  /// Receipt is stable on replay. The session is a fresh authorized view.
  @$pb.TagNumber(1)
  $fixnum.Int64 get committedStateVersion => $_getI64(0);
  @$pb.TagNumber(1)
  set committedStateVersion($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCommittedStateVersion() => $_has(0);
  @$pb.TagNumber(1)
  void clearCommittedStateVersion() => clearField(1);

  @$pb.TagNumber(2)
  $fixnum.Int64 get committedEventCursor => $_getI64(1);
  @$pb.TagNumber(2)
  set committedEventCursor($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCommittedEventCursor() => $_has(1);
  @$pb.TagNumber(2)
  void clearCommittedEventCursor() => clearField(2);

  @$pb.TagNumber(3)
  $6.SessionView get session => $_getN(2);
  @$pb.TagNumber(3)
  set session($6.SessionView v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasSession() => $_has(2);
  @$pb.TagNumber(3)
  void clearSession() => clearField(3);
  @$pb.TagNumber(3)
  $6.SessionView ensureSession() => $_ensure(2);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
