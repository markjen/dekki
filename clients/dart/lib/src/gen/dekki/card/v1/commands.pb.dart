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
  removeMember,
  endHand,
  resetChips,
  moveDeal,
  setEuchreConfig,
  setBigTwoConfig,
  setTurnTimer,
  addComputerSeat,
  removeComputerSeat,
  notSet
}

/// One command applied to a session. Exactly one `command` variant is set.
/// The command commits atomically against the session's state version: the
/// server checks the request ID (idempotency), the authority epoch, the
/// expected version and the turn token, then the game's rules. See
/// docs/api/idempotency-and-retries.md and docs/api/permissions.md.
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
    RemoveMember? removeMember,
    $1.Empty? endHand,
    $1.Empty? resetChips,
    MoveDeal? moveDeal,
    SetEuchreConfig? setEuchreConfig,
    SetBigTwoConfig? setBigTwoConfig,
    SetTurnTimer? setTurnTimer,
    ComputerSeatChange? addComputerSeat,
    ComputerSeatChange? removeComputerSeat,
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
    if (removeMember != null) {
      $result.removeMember = removeMember;
    }
    if (endHand != null) {
      $result.endHand = endHand;
    }
    if (resetChips != null) {
      $result.resetChips = resetChips;
    }
    if (moveDeal != null) {
      $result.moveDeal = moveDeal;
    }
    if (setEuchreConfig != null) {
      $result.setEuchreConfig = setEuchreConfig;
    }
    if (setBigTwoConfig != null) {
      $result.setBigTwoConfig = setBigTwoConfig;
    }
    if (setTurnTimer != null) {
      $result.setTurnTimer = setTurnTimer;
    }
    if (addComputerSeat != null) {
      $result.addComputerSeat = addComputerSeat;
    }
    if (removeComputerSeat != null) {
      $result.removeComputerSeat = removeComputerSeat;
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
    18: ApplyCommandRequest_Command.removeMember,
    19: ApplyCommandRequest_Command.endHand,
    20: ApplyCommandRequest_Command.resetChips,
    21: ApplyCommandRequest_Command.moveDeal,
    22: ApplyCommandRequest_Command.setEuchreConfig,
    23: ApplyCommandRequest_Command.setBigTwoConfig,
    24: ApplyCommandRequest_Command.setTurnTimer,
    25: ApplyCommandRequest_Command.addComputerSeat,
    26: ApplyCommandRequest_Command.removeComputerSeat,
    0: ApplyCommandRequest_Command.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ApplyCommandRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [
      5,
      6,
      7,
      8,
      9,
      10,
      11,
      12,
      13,
      14,
      15,
      17,
      18,
      19,
      20,
      21,
      22,
      23,
      24,
      25,
      26
    ])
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
    ..aOM<RemoveMember>(18, _omitFieldNames ? '' : 'removeMember',
        subBuilder: RemoveMember.create)
    ..aOM<$1.Empty>(19, _omitFieldNames ? '' : 'endHand',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(20, _omitFieldNames ? '' : 'resetChips',
        subBuilder: $1.Empty.create)
    ..aOM<MoveDeal>(21, _omitFieldNames ? '' : 'moveDeal',
        subBuilder: MoveDeal.create)
    ..aOM<SetEuchreConfig>(22, _omitFieldNames ? '' : 'setEuchreConfig',
        subBuilder: SetEuchreConfig.create)
    ..aOM<SetBigTwoConfig>(23, _omitFieldNames ? '' : 'setBigTwoConfig',
        subBuilder: SetBigTwoConfig.create)
    ..aOM<SetTurnTimer>(24, _omitFieldNames ? '' : 'setTurnTimer',
        subBuilder: SetTurnTimer.create)
    ..aOM<ComputerSeatChange>(25, _omitFieldNames ? '' : 'addComputerSeat',
        subBuilder: ComputerSeatChange.create)
    ..aOM<ComputerSeatChange>(26, _omitFieldNames ? '' : 'removeComputerSeat',
        subBuilder: ComputerSeatChange.create)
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

  /// The session the command applies to.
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

  /// Idempotency key, scoped to the authenticated principal and this
  /// operation. Reusing it with the same payload replays the committed
  /// receipt; reusing it with a different payload is refused. Kept for
  /// 24 hours; after that, reconcile and send a fresh ID.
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

  /// The state version the caller last saw. The command is refused with
  /// a stale-version error when the session has moved past it.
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

  /// The authority epoch the session must be at. It advances when the
  /// authority moves, for example on restore. Pass the epoch from the
  /// caller's latest view.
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

  /// Move a member to a seat, or to the rail. Leader only, except
  /// that a seated member may move themselves to the rail
  /// (stand up) between hands.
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

  /// Mark the caller ready (or not) for the next hand. A lobby signal
  /// only; it never gates a hand start.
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

  /// Start a hand under the selected game.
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

  /// Grant, correct or remove chips for one member. Leader only,
  /// between hands.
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

  /// A turn action inside the active hand.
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

  /// Invalidate the active invite and issue the next epoch. Owner only.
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

  /// Archive the table. Owner only, between hands.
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

  /// Set the default stack for newly funded players. Leader only,
  /// between hands; moves no chips.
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

  /// Reopen an archived table with a fresh invite epoch. Owner only.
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

  /// Leave now if idle, or retire when the current hand ends.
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

  /// Several host adjustments applied atomically. Leader only,
  /// between hands.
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

  /// Removes another member between hands (owner only, #58). The
  /// removed member becomes retired: no seat, no live views, and its
  /// stack is frozen; rejoining needs a fresh invite and a new ID.
  @$pb.TagNumber(18)
  RemoveMember get removeMember => $_getN(17);
  @$pb.TagNumber(18)
  set removeMember(RemoveMember v) {
    setField(18, v);
  }

  @$pb.TagNumber(18)
  $core.bool hasRemoveMember() => $_has(17);
  @$pb.TagNumber(18)
  void clearRemoveMember() => clearField(18);
  @$pb.TagNumber(18)
  RemoveMember ensureRemoveMember() => $_ensure(17);

  /// Settles the hand in progress (current leader only, #58): members
  /// who left mid-hand retire, their seats free and the table returns
  /// to idle, so the next hand can start.
  @$pb.TagNumber(19)
  $1.Empty get endHand => $_getN(18);
  @$pb.TagNumber(19)
  set endHand($1.Empty v) {
    setField(19, v);
  }

  @$pb.TagNumber(19)
  $core.bool hasEndHand() => $_has(18);
  @$pb.TagNumber(19)
  void clearEndHand() => clearField(19);
  @$pb.TagNumber(19)
  $1.Empty ensureEndHand() => $_ensure(18);

  /// Restore every funded member's stack to the table's default stack.
  /// Leader only, between hands only since #288 (mid-hand reset refused).
  /// Members with ledger history restore to the default; members with
  /// no entries stay at 0; members already at the default are skipped.
  /// Refused when no default stack is set.
  @$pb.TagNumber(20)
  $1.Empty get resetChips => $_getN(19);
  @$pb.TagNumber(20)
  set resetChips($1.Empty v) {
    setField(20, v);
  }

  @$pb.TagNumber(20)
  $core.bool hasResetChips() => $_has(19);
  @$pb.TagNumber(20)
  void clearResetChips() => clearField(20);
  @$pb.TagNumber(20)
  $1.Empty ensureResetChips() => $_ensure(19);

  /// Move the dealer button to another seat. Leader only, always
  /// available in any phase (#73). The seat is the flow seat
  /// (1-based, in hand order). The moved seat is the rotation origin:
  /// it deals the next hand when the table is between hands, and the
  /// seat after it deals when a hand is in progress or just settled.
  @$pb.TagNumber(21)
  MoveDeal get moveDeal => $_getN(20);
  @$pb.TagNumber(21)
  set moveDeal(MoveDeal v) {
    setField(21, v);
  }

  @$pb.TagNumber(21)
  $core.bool hasMoveDeal() => $_has(20);
  @$pb.TagNumber(21)
  void clearMoveDeal() => clearField(21);
  @$pb.TagNumber(21)
  MoveDeal ensureMoveDeal() => $_ensure(20);

  /// Set the Euchre variant options for the next hand (#42). Owner or
  /// leader, between hands only: the hand in progress keeps the config
  /// it was dealt under.
  @$pb.TagNumber(22)
  SetEuchreConfig get setEuchreConfig => $_getN(21);
  @$pb.TagNumber(22)
  set setEuchreConfig(SetEuchreConfig v) {
    setField(22, v);
  }

  @$pb.TagNumber(22)
  $core.bool hasSetEuchreConfig() => $_has(21);
  @$pb.TagNumber(22)
  void clearSetEuchreConfig() => clearField(22);
  @$pb.TagNumber(22)
  SetEuchreConfig ensureSetEuchreConfig() => $_ensure(21);

  /// Set the Big Two variant options for the next hand (#550). Owner or
  /// leader, between hands only: the hand in progress keeps the config
  /// it was dealt under.
  @$pb.TagNumber(23)
  SetBigTwoConfig get setBigTwoConfig => $_getN(22);
  @$pb.TagNumber(23)
  set setBigTwoConfig(SetBigTwoConfig v) {
    setField(23, v);
  }

  @$pb.TagNumber(23)
  $core.bool hasSetBigTwoConfig() => $_has(22);
  @$pb.TagNumber(23)
  void clearSetBigTwoConfig() => clearField(23);
  @$pb.TagNumber(23)
  SetBigTwoConfig ensureSetBigTwoConfig() => $_ensure(22);

  /// Set the host turn-timer table setting (#581). Owner or leader,
  /// between hands only: the hand in progress keeps the timer it was
  /// dealt under, and a change takes effect at the next deal.
  @$pb.TagNumber(24)
  SetTurnTimer get setTurnTimer => $_getN(23);
  @$pb.TagNumber(24)
  set setTurnTimer(SetTurnTimer v) {
    setField(24, v);
  }

  @$pb.TagNumber(24)
  $core.bool hasSetTurnTimer() => $_has(23);
  @$pb.TagNumber(24)
  void clearSetTurnTimer() => clearField(24);
  @$pb.TagNumber(24)
  SetTurnTimer ensureSetTurnTimer() => $_ensure(23);

  /// Fill an empty seat with a computer player (#1563, #1564,
  /// spec/ComputerSeats.tla `AddComputer`). Acting leader only,
  /// between hands only; refused for a game played for chips
  /// (Hold'em) and for an occupied or out-of-range seat. The seat
  /// then appears in `SessionView.computer_seats`.
  @$pb.TagNumber(25)
  ComputerSeatChange get addComputerSeat => $_getN(24);
  @$pb.TagNumber(25)
  set addComputerSeat(ComputerSeatChange v) {
    setField(25, v);
  }

  @$pb.TagNumber(25)
  $core.bool hasAddComputerSeat() => $_has(24);
  @$pb.TagNumber(25)
  void clearAddComputerSeat() => clearField(25);
  @$pb.TagNumber(25)
  ComputerSeatChange ensureAddComputerSeat() => $_ensure(24);

  /// Empty a seat held by a computer player (#1563, #1564,
  /// spec/ComputerSeats.tla `RemoveComputer`). Acting leader only,
  /// between hands only; refused when the seat holds no computer
  /// player.
  @$pb.TagNumber(26)
  ComputerSeatChange get removeComputerSeat => $_getN(25);
  @$pb.TagNumber(26)
  set removeComputerSeat(ComputerSeatChange v) {
    setField(26, v);
  }

  @$pb.TagNumber(26)
  $core.bool hasRemoveComputerSeat() => $_has(25);
  @$pb.TagNumber(26)
  void clearRemoveComputerSeat() => clearField(26);
  @$pb.TagNumber(26)
  ComputerSeatChange ensureRemoveComputerSeat() => $_ensure(25);
}

/// Add or remove a computer player in one seat (#1563, #1564). Acting
/// leader only, between hands only.
class ComputerSeatChange extends $pb.GeneratedMessage {
  factory ComputerSeatChange({
    $core.int? seatNumber,
  }) {
    final $result = create();
    if (seatNumber != null) {
      $result.seatNumber = seatNumber;
    }
    return $result;
  }
  ComputerSeatChange._() : super();
  factory ComputerSeatChange.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ComputerSeatChange.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ComputerSeatChange',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seatNumber', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ComputerSeatChange clone() => ComputerSeatChange()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ComputerSeatChange copyWith(void Function(ComputerSeatChange) updates) =>
      super.copyWith((message) => updates(message as ComputerSeatChange))
          as ComputerSeatChange;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ComputerSeatChange create() => ComputerSeatChange._();
  ComputerSeatChange createEmptyInstance() => create();
  static $pb.PbList<ComputerSeatChange> createRepeated() =>
      $pb.PbList<ComputerSeatChange>();
  @$core.pragma('dart2js:noInline')
  static ComputerSeatChange getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ComputerSeatChange>(create);
  static ComputerSeatChange? _defaultInstance;

  /// The seat number (1-based, in seat order) to fill with a computer
  /// player, or to empty of one.
  @$pb.TagNumber(1)
  $core.int get seatNumber => $_getIZ(0);
  @$pb.TagNumber(1)
  set seatNumber($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSeatNumber() => $_has(0);
  @$pb.TagNumber(1)
  void clearSeatNumber() => clearField(1);
}

/// Set the host turn-timer table setting (#581). Owner or leader,
/// between hands only. Off by default.
class SetTurnTimer extends $pb.GeneratedMessage {
  factory SetTurnTimer({
    $core.int? seconds,
  }) {
    final $result = create();
    if (seconds != null) {
      $result.seconds = seconds;
    }
    return $result;
  }
  SetTurnTimer._() : super();
  factory SetTurnTimer.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SetTurnTimer.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SetTurnTimer',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seconds', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SetTurnTimer clone() => SetTurnTimer()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SetTurnTimer copyWith(void Function(SetTurnTimer) updates) =>
      super.copyWith((message) => updates(message as SetTurnTimer))
          as SetTurnTimer;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SetTurnTimer create() => SetTurnTimer._();
  SetTurnTimer createEmptyInstance() => create();
  static $pb.PbList<SetTurnTimer> createRepeated() =>
      $pb.PbList<SetTurnTimer>();
  @$core.pragma('dart2js:noInline')
  static SetTurnTimer getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SetTurnTimer>(create);
  static SetTurnTimer? _defaultInstance;

  /// Seconds per turn: 15, 30, 60 or 120. Absent turns the timer off.
  /// Any other value is refused and changes nothing.
  @$pb.TagNumber(1)
  $core.int get seconds => $_getIZ(0);
  @$pb.TagNumber(1)
  set seconds($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSeconds() => $_has(0);
  @$pb.TagNumber(1)
  void clearSeconds() => clearField(1);
}

/// Set the Euchre variant options for the next hand (#42). Owner or
/// leader, between hands only.
class SetEuchreConfig extends $pb.GeneratedMessage {
  factory SetEuchreConfig({
    $core.bool? stickTheDealer,
    $core.bool? allowDefendAlone,
  }) {
    final $result = create();
    if (stickTheDealer != null) {
      $result.stickTheDealer = stickTheDealer;
    }
    if (allowDefendAlone != null) {
      $result.allowDefendAlone = allowDefendAlone;
    }
    return $result;
  }
  SetEuchreConfig._() : super();
  factory SetEuchreConfig.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SetEuchreConfig.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SetEuchreConfig',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'stickTheDealer')
    ..aOB(2, _omitFieldNames ? '' : 'allowDefendAlone')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SetEuchreConfig clone() => SetEuchreConfig()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SetEuchreConfig copyWith(void Function(SetEuchreConfig) updates) =>
      super.copyWith((message) => updates(message as SetEuchreConfig))
          as SetEuchreConfig;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SetEuchreConfig create() => SetEuchreConfig._();
  SetEuchreConfig createEmptyInstance() => create();
  static $pb.PbList<SetEuchreConfig> createRepeated() =>
      $pb.PbList<SetEuchreConfig>();
  @$core.pragma('dart2js:noInline')
  static SetEuchreConfig getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SetEuchreConfig>(create);
  static SetEuchreConfig? _defaultInstance;

  /// When the second trump round passes out, the dealer must name trump.
  /// When false, the hand is thrown in and redealt instead. Official
  /// default (confirmed Dec 6, 2026): true.
  @$pb.TagNumber(1)
  $core.bool get stickTheDealer => $_getBF(0);
  @$pb.TagNumber(1)
  set stickTheDealer($core.bool v) {
    $_setBool(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStickTheDealer() => $_has(0);
  @$pb.TagNumber(1)
  void clearStickTheDealer() => clearField(1);

  /// Whether a defender may defend alone against a lone maker. Official
  /// default (confirmed Dec 6, 2026): false — only the maker may go
  /// alone. See EuchreRules.allow_defend_alone for the flow.
  @$pb.TagNumber(2)
  $core.bool get allowDefendAlone => $_getBF(1);
  @$pb.TagNumber(2)
  set allowDefendAlone($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasAllowDefendAlone() => $_has(1);
  @$pb.TagNumber(2)
  void clearAllowDefendAlone() => clearField(2);
}

/// Set the Big Two variant options for the next hand (#550). Owner or
/// leader, between hands only.
class SetBigTwoConfig extends $pb.GeneratedMessage {
  factory SetBigTwoConfig({
    $core.bool? threeDiamondsEveryHand,
    $core.bool? stopOnFirstOut,
  }) {
    final $result = create();
    if (threeDiamondsEveryHand != null) {
      $result.threeDiamondsEveryHand = threeDiamondsEveryHand;
    }
    if (stopOnFirstOut != null) {
      $result.stopOnFirstOut = stopOnFirstOut;
    }
    return $result;
  }
  SetBigTwoConfig._() : super();
  factory SetBigTwoConfig.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SetBigTwoConfig.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SetBigTwoConfig',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'threeDiamondsEveryHand')
    ..aOB(2, _omitFieldNames ? '' : 'stopOnFirstOut')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SetBigTwoConfig clone() => SetBigTwoConfig()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SetBigTwoConfig copyWith(void Function(SetBigTwoConfig) updates) =>
      super.copyWith((message) => updates(message as SetBigTwoConfig))
          as SetBigTwoConfig;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SetBigTwoConfig create() => SetBigTwoConfig._();
  SetBigTwoConfig createEmptyInstance() => create();
  static $pb.PbList<SetBigTwoConfig> createRepeated() =>
      $pb.PbList<SetBigTwoConfig>();
  @$core.pragma('dart2js:noInline')
  static SetBigTwoConfig getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SetBigTwoConfig>(create);
  static SetBigTwoConfig? _defaultInstance;

  /// When true, the holder of 3♦ leads every hand and must include 3♦ in
  /// the opening play. Official default: false (previous hand's 1st-place
  /// finisher leads hands 2 and later with any legal combination).
  @$pb.TagNumber(1)
  $core.bool get threeDiamondsEveryHand => $_getBF(0);
  @$pb.TagNumber(1)
  set threeDiamondsEveryHand($core.bool v) {
    $_setBool(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasThreeDiamondsEveryHand() => $_has(0);
  @$pb.TagNumber(1)
  void clearThreeDiamondsEveryHand() => clearField(1);

  /// When true, the hand stops when the first player goes out and the
  /// remaining three players are ranked by cards left. Official default:
  /// false (play continues to a full finishing order).
  @$pb.TagNumber(2)
  $core.bool get stopOnFirstOut => $_getBF(1);
  @$pb.TagNumber(2)
  set stopOnFirstOut($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasStopOnFirstOut() => $_has(1);
  @$pb.TagNumber(2)
  void clearStopOnFirstOut() => clearField(2);
}

/// Move a member to a seat, or back to the rail. Leader only, except
/// that a seated member naming themselves with no seat stands up to
/// the rail between hands; moving anyone to a seat, or another member
/// to the rail, stays leader only.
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

  /// The member to move.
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

/// Mark the caller ready (or not) for the next hand.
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

  /// The caller's new ready flag.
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

/// Remove another member from the session. Owner only, between hands.
class RemoveMember extends $pb.GeneratedMessage {
  factory RemoveMember({
    $core.String? memberId,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    return $result;
  }
  RemoveMember._() : super();
  factory RemoveMember.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory RemoveMember.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'RemoveMember',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  RemoveMember clone() => RemoveMember()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  RemoveMember copyWith(void Function(RemoveMember) updates) =>
      super.copyWith((message) => updates(message as RemoveMember))
          as RemoveMember;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static RemoveMember create() => RemoveMember._();
  RemoveMember createEmptyInstance() => create();
  static $pb.PbList<RemoveMember> createRepeated() =>
      $pb.PbList<RemoveMember>();
  @$core.pragma('dart2js:noInline')
  static RemoveMember getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<RemoveMember>(create);
  static RemoveMember? _defaultInstance;

  /// The member to remove.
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
}

/// Move the dealer button to another seat. Leader only.
class MoveDeal extends $pb.GeneratedMessage {
  factory MoveDeal({
    $core.int? seatNumber,
  }) {
    final $result = create();
    if (seatNumber != null) {
      $result.seatNumber = seatNumber;
    }
    return $result;
  }
  MoveDeal._() : super();
  factory MoveDeal.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory MoveDeal.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'MoveDeal',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seatNumber', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  MoveDeal clone() => MoveDeal()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  MoveDeal copyWith(void Function(MoveDeal) updates) =>
      super.copyWith((message) => updates(message as MoveDeal)) as MoveDeal;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static MoveDeal create() => MoveDeal._();
  MoveDeal createEmptyInstance() => create();
  static $pb.PbList<MoveDeal> createRepeated() => $pb.PbList<MoveDeal>();
  @$core.pragma('dart2js:noInline')
  static MoveDeal getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<MoveDeal>(create);
  static MoveDeal? _defaultInstance;

  /// The flow seat (1-based, in hand order) the dealer button moves to.
  @$pb.TagNumber(1)
  $core.int get seatNumber => $_getIZ(0);
  @$pb.TagNumber(1)
  set seatNumber($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSeatNumber() => $_has(0);
  @$pb.TagNumber(1)
  void clearSeatNumber() => clearField(1);
}

/// One host stack adjustment (#63). Leader only, between hands.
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

  /// The member whose stack changes.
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

  /// Signed change in chips. The sign must match `kind`: positive for a
  /// grant, either sign for a correction, negative for a removal.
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

  /// The host's note; required, non-empty. Recorded as the ledger reason.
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

  /// The adjustments, in order. Must be non-empty.
  @$pb.TagNumber(1)
  $core.List<AdjustStack> get adjustments => $_getList(0);
}

enum TurnCommand_Action { hearts, holdEm, bigTwo, euchre, notSet }

/// A turn action inside the active hand. Exactly one per-game slot is set:
/// each game sends its turn action through its own slot, so there is
/// exactly one way to send each action.
class TurnCommand extends $pb.GeneratedMessage {
  factory TurnCommand({
    $core.String? handId,
    $3.HeartsCommand? hearts,
    $2.HoldEmCommand? holdEm,
    $4.BigTwoCommand? bigTwo,
    $5.EuchreCommand? euchre,
  }) {
    final $result = create();
    if (handId != null) {
      $result.handId = handId;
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
    ..oo(0, [12, 13, 14, 15])
    ..aOS(1, _omitFieldNames ? '' : 'handId')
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

  /// The hand the action belongs to.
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

  /// A Hearts turn action.
  @$pb.TagNumber(12)
  $3.HeartsCommand get hearts => $_getN(1);
  @$pb.TagNumber(12)
  set hearts($3.HeartsCommand v) {
    setField(12, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasHearts() => $_has(1);
  @$pb.TagNumber(12)
  void clearHearts() => clearField(12);
  @$pb.TagNumber(12)
  $3.HeartsCommand ensureHearts() => $_ensure(1);

  /// A Texas Hold'em turn action.
  @$pb.TagNumber(13)
  $2.HoldEmCommand get holdEm => $_getN(2);
  @$pb.TagNumber(13)
  set holdEm($2.HoldEmCommand v) {
    setField(13, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasHoldEm() => $_has(2);
  @$pb.TagNumber(13)
  void clearHoldEm() => clearField(13);
  @$pb.TagNumber(13)
  $2.HoldEmCommand ensureHoldEm() => $_ensure(2);

  /// A Big Two turn action.
  @$pb.TagNumber(14)
  $4.BigTwoCommand get bigTwo => $_getN(3);
  @$pb.TagNumber(14)
  set bigTwo($4.BigTwoCommand v) {
    setField(14, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasBigTwo() => $_has(3);
  @$pb.TagNumber(14)
  void clearBigTwo() => clearField(14);
  @$pb.TagNumber(14)
  $4.BigTwoCommand ensureBigTwo() => $_ensure(3);

  /// A Euchre turn action.
  @$pb.TagNumber(15)
  $5.EuchreCommand get euchre => $_getN(4);
  @$pb.TagNumber(15)
  set euchre($5.EuchreCommand v) {
    setField(15, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasEuchre() => $_has(4);
  @$pb.TagNumber(15)
  void clearEuchre() => clearField(15);
  @$pb.TagNumber(15)
  $5.EuchreCommand ensureEuchre() => $_ensure(4);
}

/// The receipt for a committed command, plus a fresh authorized view when
/// the caller is still an active member.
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

  /// The event cursor the command committed at; resume ReadEvents after it.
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

  /// A fresh authorized view of the session after the command. Absent when
  /// the command retired the caller (LeaveSession between hands): the
  /// receipt still proves the committed membership change (#354).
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
