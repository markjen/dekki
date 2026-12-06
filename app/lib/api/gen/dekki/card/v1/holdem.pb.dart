//
//  Generated code. Do not modify.
//  source: dekki/card/v1/holdem.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:fixnum/fixnum.dart' as $fixnum;
import 'package:protobuf/protobuf.dart' as $pb;

import 'common.pb.dart' as $1;
import 'holdem.pbenum.dart';

export 'holdem.pbenum.dart';

/// Texas Hold'em rules for one game run (holdem v1; see
/// docs/rules/holdem.md). Blinds are fixed for the run; antes and live
/// straddles are not supported in v1.
class HoldEmRules extends $pb.GeneratedMessage {
  factory HoldEmRules({
    $fixnum.Int64? smallBlind,
    $fixnum.Int64? bigBlind,
    $fixnum.Int64? startingStack,
    $core.int? maxSeats,
  }) {
    final $result = create();
    if (smallBlind != null) {
      $result.smallBlind = smallBlind;
    }
    if (bigBlind != null) {
      $result.bigBlind = bigBlind;
    }
    if (startingStack != null) {
      $result.startingStack = startingStack;
    }
    if (maxSeats != null) {
      $result.maxSeats = maxSeats;
    }
    return $result;
  }
  HoldEmRules._() : super();
  factory HoldEmRules.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmRules.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmRules',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'smallBlind', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'bigBlind', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        3, _omitFieldNames ? '' : 'startingStack', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$core.int>(4, _omitFieldNames ? '' : 'maxSeats', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmRules clone() => HoldEmRules()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmRules copyWith(void Function(HoldEmRules) updates) =>
      super.copyWith((message) => updates(message as HoldEmRules))
          as HoldEmRules;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmRules create() => HoldEmRules._();
  HoldEmRules createEmptyInstance() => create();
  static $pb.PbList<HoldEmRules> createRepeated() => $pb.PbList<HoldEmRules>();
  @$core.pragma('dart2js:noInline')
  static HoldEmRules getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmRules>(create);
  static HoldEmRules? _defaultInstance;

  /// The small blind, in chips.
  @$pb.TagNumber(1)
  $fixnum.Int64 get smallBlind => $_getI64(0);
  @$pb.TagNumber(1)
  set smallBlind($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSmallBlind() => $_has(0);
  @$pb.TagNumber(1)
  void clearSmallBlind() => clearField(1);

  /// The big blind, in chips.
  @$pb.TagNumber(2)
  $fixnum.Int64 get bigBlind => $_getI64(1);
  @$pb.TagNumber(2)
  set bigBlind($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasBigBlind() => $_has(1);
  @$pb.TagNumber(2)
  void clearBigBlind() => clearField(2);

  /// Default per-seat stack for a hand dealt without explicit stacks.
  /// Not yet wired to the module config (see #64): the run layer passes
  /// real per-seat stacks when it deals with them.
  @$pb.TagNumber(3)
  $fixnum.Int64 get startingStack => $_getI64(2);
  @$pb.TagNumber(3)
  set startingStack($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasStartingStack() => $_has(2);
  @$pb.TagNumber(3)
  void clearStartingStack() => clearField(3);

  /// The table's seat count: 6, 9 or 10. 0 means the default (10), so
  /// older clients that omit the field keep the 10-seat table.
  @$pb.TagNumber(4)
  $core.int get maxSeats => $_getIZ(3);
  @$pb.TagNumber(4)
  set maxSeats($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasMaxSeats() => $_has(3);
  @$pb.TagNumber(4)
  void clearMaxSeats() => clearField(4);
}

/// One pot: its amount and the members eligible to win it.
class Pot extends $pb.GeneratedMessage {
  factory Pot({
    $fixnum.Int64? amount,
    $core.Iterable<$core.String>? eligibleMemberIds,
    $core.Iterable<$core.String>? winnerMemberIds,
    $core.bool? isRefund,
  }) {
    final $result = create();
    if (amount != null) {
      $result.amount = amount;
    }
    if (eligibleMemberIds != null) {
      $result.eligibleMemberIds.addAll(eligibleMemberIds);
    }
    if (winnerMemberIds != null) {
      $result.winnerMemberIds.addAll(winnerMemberIds);
    }
    if (isRefund != null) {
      $result.isRefund = isRefund;
    }
    return $result;
  }
  Pot._() : super();
  factory Pot.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Pot.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Pot',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(1, _omitFieldNames ? '' : 'amount', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..pPS(2, _omitFieldNames ? '' : 'eligibleMemberIds')
    ..pPS(3, _omitFieldNames ? '' : 'winnerMemberIds')
    ..aOB(4, _omitFieldNames ? '' : 'isRefund')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Pot clone() => Pot()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Pot copyWith(void Function(Pot) updates) =>
      super.copyWith((message) => updates(message as Pot)) as Pot;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Pot create() => Pot._();
  Pot createEmptyInstance() => create();
  static $pb.PbList<Pot> createRepeated() => $pb.PbList<Pot>();
  @$core.pragma('dart2js:noInline')
  static Pot getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Pot>(create);
  static Pot? _defaultInstance;

  /// The chips in this pot.
  @$pb.TagNumber(1)
  $fixnum.Int64 get amount => $_getI64(0);
  @$pb.TagNumber(1)
  set amount($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasAmount() => $_has(0);
  @$pb.TagNumber(1)
  void clearAmount() => clearField(1);

  /// The members eligible to win this pot.
  @$pb.TagNumber(2)
  $core.List<$core.String> get eligibleMemberIds => $_getList(1);

  /// The members this pot went to, set once the hand is complete and
  /// empty while it is in play: the tied best eligible hands at showdown
  /// (in odd-chip order), the sole remaining member on a fold win, or the
  /// sole contributor a refund pot returns to (#367).
  @$pb.TagNumber(3)
  $core.List<$core.String> get winnerMemberIds => $_getList(2);

  /// True when this pot returns to its sole contributor because their
  /// chips were never called (a refund layer, #79), as opposed to a win:
  /// a sole eligible winner and a sole eligible refund recipient both
  /// name one member in `winner_member_ids`, so this flag is what tells
  /// them apart. False for in-play pots and fold wins.
  @$pb.TagNumber(4)
  $core.bool get isRefund => $_getBF(3);
  @$pb.TagNumber(4)
  set isRefund($core.bool v) {
    $_setBool(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasIsRefund() => $_has(3);
  @$pb.TagNumber(4)
  void clearIsRefund() => clearField(4);
}

/// A call: the extra chips needed to match the current bet.
class CallOption extends $pb.GeneratedMessage {
  factory CallOption({
    $fixnum.Int64? additionalChips,
  }) {
    final $result = create();
    if (additionalChips != null) {
      $result.additionalChips = additionalChips;
    }
    return $result;
  }
  CallOption._() : super();
  factory CallOption.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CallOption.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CallOption',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'additionalChips', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CallOption clone() => CallOption()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CallOption copyWith(void Function(CallOption) updates) =>
      super.copyWith((message) => updates(message as CallOption)) as CallOption;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CallOption create() => CallOption._();
  CallOption createEmptyInstance() => create();
  static $pb.PbList<CallOption> createRepeated() => $pb.PbList<CallOption>();
  @$core.pragma('dart2js:noInline')
  static CallOption getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CallOption>(create);
  static CallOption? _defaultInstance;

  /// Additional chips to call with.
  @$pb.TagNumber(1)
  $fixnum.Int64 get additionalChips => $_getI64(0);
  @$pb.TagNumber(1)
  set additionalChips($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasAdditionalChips() => $_has(0);
  @$pb.TagNumber(1)
  void clearAdditionalChips() => clearField(1);
}

/// A bet or raise, as a range of cumulative street totals.
class WagerOption extends $pb.GeneratedMessage {
  factory WagerOption({
    $fixnum.Int64? minStreetTotal,
    $fixnum.Int64? maxStreetTotal,
  }) {
    final $result = create();
    if (minStreetTotal != null) {
      $result.minStreetTotal = minStreetTotal;
    }
    if (maxStreetTotal != null) {
      $result.maxStreetTotal = maxStreetTotal;
    }
    return $result;
  }
  WagerOption._() : super();
  factory WagerOption.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory WagerOption.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'WagerOption',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'minStreetTotal', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'maxStreetTotal', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  WagerOption clone() => WagerOption()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  WagerOption copyWith(void Function(WagerOption) updates) =>
      super.copyWith((message) => updates(message as WagerOption))
          as WagerOption;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static WagerOption create() => WagerOption._();
  WagerOption createEmptyInstance() => create();
  static $pb.PbList<WagerOption> createRepeated() => $pb.PbList<WagerOption>();
  @$core.pragma('dart2js:noInline')
  static WagerOption getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<WagerOption>(create);
  static WagerOption? _defaultInstance;

  /// The minimum total the player may commit on this street.
  @$pb.TagNumber(1)
  $fixnum.Int64 get minStreetTotal => $_getI64(0);
  @$pb.TagNumber(1)
  set minStreetTotal($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasMinStreetTotal() => $_has(0);
  @$pb.TagNumber(1)
  void clearMinStreetTotal() => clearField(1);

  /// The maximum total the player may commit on this street.
  @$pb.TagNumber(2)
  $fixnum.Int64 get maxStreetTotal => $_getI64(1);
  @$pb.TagNumber(2)
  set maxStreetTotal($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasMaxStreetTotal() => $_has(1);
  @$pb.TagNumber(2)
  void clearMaxStreetTotal() => clearField(2);
}

/// Going all-in, at the player's full remaining street total.
class AllInOption extends $pb.GeneratedMessage {
  factory AllInOption({
    $fixnum.Int64? streetTotal,
  }) {
    final $result = create();
    if (streetTotal != null) {
      $result.streetTotal = streetTotal;
    }
    return $result;
  }
  AllInOption._() : super();
  factory AllInOption.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory AllInOption.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'AllInOption',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$fixnum.Int64>(
        1, _omitFieldNames ? '' : 'streetTotal', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  AllInOption clone() => AllInOption()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  AllInOption copyWith(void Function(AllInOption) updates) =>
      super.copyWith((message) => updates(message as AllInOption))
          as AllInOption;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static AllInOption create() => AllInOption._();
  AllInOption createEmptyInstance() => create();
  static $pb.PbList<AllInOption> createRepeated() => $pb.PbList<AllInOption>();
  @$core.pragma('dart2js:noInline')
  static AllInOption getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<AllInOption>(create);
  static AllInOption? _defaultInstance;

  /// The player's total commitment on this street when all-in.
  @$pb.TagNumber(1)
  $fixnum.Int64 get streetTotal => $_getI64(0);
  @$pb.TagNumber(1)
  set streetTotal($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStreetTotal() => $_has(0);
  @$pb.TagNumber(1)
  void clearStreetTotal() => clearField(1);
}

/// One betting action, as recorded in the event log.
class BettingEvent extends $pb.GeneratedMessage {
  factory BettingEvent({
    $core.String? memberId,
    BetKind? kind,
    $fixnum.Int64? additionalChips,
    $fixnum.Int64? streetTotal,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (kind != null) {
      $result.kind = kind;
    }
    if (additionalChips != null) {
      $result.additionalChips = additionalChips;
    }
    if (streetTotal != null) {
      $result.streetTotal = streetTotal;
    }
    return $result;
  }
  BettingEvent._() : super();
  factory BettingEvent.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BettingEvent.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BettingEvent',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..e<BetKind>(2, _omitFieldNames ? '' : 'kind', $pb.PbFieldType.OE,
        defaultOrMaker: BetKind.BET_KIND_UNSPECIFIED,
        valueOf: BetKind.valueOf,
        enumValues: BetKind.values)
    ..a<$fixnum.Int64>(
        3, _omitFieldNames ? '' : 'additionalChips', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        4, _omitFieldNames ? '' : 'streetTotal', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BettingEvent clone() => BettingEvent()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BettingEvent copyWith(void Function(BettingEvent) updates) =>
      super.copyWith((message) => updates(message as BettingEvent))
          as BettingEvent;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BettingEvent create() => BettingEvent._();
  BettingEvent createEmptyInstance() => create();
  static $pb.PbList<BettingEvent> createRepeated() =>
      $pb.PbList<BettingEvent>();
  @$core.pragma('dart2js:noInline')
  static BettingEvent getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BettingEvent>(create);
  static BettingEvent? _defaultInstance;

  /// The member who bet.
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

  /// The kind of bet.
  @$pb.TagNumber(2)
  BetKind get kind => $_getN(1);
  @$pb.TagNumber(2)
  set kind(BetKind v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasKind() => $_has(1);
  @$pb.TagNumber(2)
  void clearKind() => clearField(2);

  /// Additional chips put in by this action.
  @$pb.TagNumber(3)
  $fixnum.Int64 get additionalChips => $_getI64(2);
  @$pb.TagNumber(3)
  set additionalChips($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasAdditionalChips() => $_has(2);
  @$pb.TagNumber(3)
  void clearAdditionalChips() => clearField(3);

  /// The member's cumulative total on this street after the action.
  @$pb.TagNumber(4)
  $fixnum.Int64 get streetTotal => $_getI64(3);
  @$pb.TagNumber(4)
  set streetTotal($fixnum.Int64 v) {
    $_setInt64(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasStreetTotal() => $_has(3);
  @$pb.TagNumber(4)
  void clearStreetTotal() => clearField(4);
}

enum HoldEmLegalAction_Action { check_1, call, wager, fold, allIn, notSet }

/// A legal action for the viewing seat, with the ranges the engine
/// computes (`LegalOptions`): the wager carries the minimum and maximum
/// cumulative street totals, the all-in carries its street total.
class HoldEmLegalAction extends $pb.GeneratedMessage {
  factory HoldEmLegalAction({
    $1.Empty? check_1,
    CallOption? call,
    WagerOption? wager,
    $1.Empty? fold,
    AllInOption? allIn,
  }) {
    final $result = create();
    if (check_1 != null) {
      $result.check_1 = check_1;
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
  HoldEmLegalAction._() : super();
  factory HoldEmLegalAction.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmLegalAction.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, HoldEmLegalAction_Action>
      _HoldEmLegalAction_ActionByTag = {
    1: HoldEmLegalAction_Action.check_1,
    2: HoldEmLegalAction_Action.call,
    3: HoldEmLegalAction_Action.wager,
    4: HoldEmLegalAction_Action.fold,
    5: HoldEmLegalAction_Action.allIn,
    0: HoldEmLegalAction_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmLegalAction',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4, 5])
    ..aOM<$1.Empty>(1, _omitFieldNames ? '' : 'check',
        subBuilder: $1.Empty.create)
    ..aOM<CallOption>(2, _omitFieldNames ? '' : 'call',
        subBuilder: CallOption.create)
    ..aOM<WagerOption>(3, _omitFieldNames ? '' : 'wager',
        subBuilder: WagerOption.create)
    ..aOM<$1.Empty>(4, _omitFieldNames ? '' : 'fold',
        subBuilder: $1.Empty.create)
    ..aOM<AllInOption>(5, _omitFieldNames ? '' : 'allIn',
        subBuilder: AllInOption.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmLegalAction clone() => HoldEmLegalAction()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmLegalAction copyWith(void Function(HoldEmLegalAction) updates) =>
      super.copyWith((message) => updates(message as HoldEmLegalAction))
          as HoldEmLegalAction;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmLegalAction create() => HoldEmLegalAction._();
  HoldEmLegalAction createEmptyInstance() => create();
  static $pb.PbList<HoldEmLegalAction> createRepeated() =>
      $pb.PbList<HoldEmLegalAction>();
  @$core.pragma('dart2js:noInline')
  static HoldEmLegalAction getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmLegalAction>(create);
  static HoldEmLegalAction? _defaultInstance;

  HoldEmLegalAction_Action whichAction() =>
      _HoldEmLegalAction_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Check: pass without putting chips in.
  @$pb.TagNumber(1)
  $1.Empty get check_1 => $_getN(0);
  @$pb.TagNumber(1)
  set check_1($1.Empty v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCheck_1() => $_has(0);
  @$pb.TagNumber(1)
  void clearCheck_1() => clearField(1);
  @$pb.TagNumber(1)
  $1.Empty ensureCheck_1() => $_ensure(0);

  /// Call: match the current bet.
  @$pb.TagNumber(2)
  CallOption get call => $_getN(1);
  @$pb.TagNumber(2)
  set call(CallOption v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCall() => $_has(1);
  @$pb.TagNumber(2)
  void clearCall() => clearField(2);
  @$pb.TagNumber(2)
  CallOption ensureCall() => $_ensure(1);

  /// Bet or raise, within the given street-total range.
  @$pb.TagNumber(3)
  WagerOption get wager => $_getN(2);
  @$pb.TagNumber(3)
  set wager(WagerOption v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasWager() => $_has(2);
  @$pb.TagNumber(3)
  void clearWager() => clearField(3);
  @$pb.TagNumber(3)
  WagerOption ensureWager() => $_ensure(2);

  /// Fold: give up the hand.
  @$pb.TagNumber(4)
  $1.Empty get fold => $_getN(3);
  @$pb.TagNumber(4)
  set fold($1.Empty v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasFold() => $_has(3);
  @$pb.TagNumber(4)
  void clearFold() => clearField(4);
  @$pb.TagNumber(4)
  $1.Empty ensureFold() => $_ensure(3);

  /// Go all-in.
  @$pb.TagNumber(5)
  AllInOption get allIn => $_getN(4);
  @$pb.TagNumber(5)
  set allIn(AllInOption v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasAllIn() => $_has(4);
  @$pb.TagNumber(5)
  void clearAllIn() => clearField(5);
  @$pb.TagNumber(5)
  AllInOption ensureAllIn() => $_ensure(4);
}

/// One contender's hand at showdown.
class HoldEmReveal extends $pb.GeneratedMessage {
  factory HoldEmReveal({
    $core.int? seat,
    $core.Iterable<$1.Card>? holeCards,
    $core.String? handName,
    $core.bool? shown,
  }) {
    final $result = create();
    if (seat != null) {
      $result.seat = seat;
    }
    if (holeCards != null) {
      $result.holeCards.addAll(holeCards);
    }
    if (handName != null) {
      $result.handName = handName;
    }
    if (shown != null) {
      $result.shown = shown;
    }
    return $result;
  }
  HoldEmReveal._() : super();
  factory HoldEmReveal.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmReveal.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmReveal',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seat', $pb.PbFieldType.OU3)
    ..pc<$1.Card>(2, _omitFieldNames ? '' : 'holeCards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..aOS(3, _omitFieldNames ? '' : 'handName')
    ..aOB(4, _omitFieldNames ? '' : 'shown')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmReveal clone() => HoldEmReveal()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmReveal copyWith(void Function(HoldEmReveal) updates) =>
      super.copyWith((message) => updates(message as HoldEmReveal))
          as HoldEmReveal;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmReveal create() => HoldEmReveal._();
  HoldEmReveal createEmptyInstance() => create();
  static $pb.PbList<HoldEmReveal> createRepeated() =>
      $pb.PbList<HoldEmReveal>();
  @$core.pragma('dart2js:noInline')
  static HoldEmReveal getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmReveal>(create);
  static HoldEmReveal? _defaultInstance;

  /// Seats are 1-based.
  @$pb.TagNumber(1)
  $core.int get seat => $_getIZ(0);
  @$pb.TagNumber(1)
  set seat($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSeat() => $_has(0);
  @$pb.TagNumber(1)
  void clearSeat() => clearField(1);

  /// The seat's hole cards.
  @$pb.TagNumber(2)
  $core.List<$1.Card> get holeCards => $_getList(1);

  /// Best-hand label, e.g. "Royal Flush"; empty when the hand is mucked.
  @$pb.TagNumber(3)
  $core.String get handName => $_getSZ(2);
  @$pb.TagNumber(3)
  set handName($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHandName() => $_has(2);
  @$pb.TagNumber(3)
  void clearHandName() => clearField(3);

  /// True when the hole cards are revealed to everyone; false when the
  /// hand was mucked and stays hidden from other players.
  @$pb.TagNumber(4)
  $core.bool get shown => $_getBF(3);
  @$pb.TagNumber(4)
  set shown($core.bool v) {
    $_setBool(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasShown() => $_has(3);
  @$pb.TagNumber(4)
  void clearShown() => clearField(4);
}

/// Chips awarded to one seat at settlement (pot credits, odd chips
/// included). Integral chips; the awards sum to the pot.
class HoldEmAward extends $pb.GeneratedMessage {
  factory HoldEmAward({
    $core.int? seat,
    $fixnum.Int64? amount,
  }) {
    final $result = create();
    if (seat != null) {
      $result.seat = seat;
    }
    if (amount != null) {
      $result.amount = amount;
    }
    return $result;
  }
  HoldEmAward._() : super();
  factory HoldEmAward.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmAward.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmAward',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seat', $pb.PbFieldType.OU3)
    ..a<$fixnum.Int64>(2, _omitFieldNames ? '' : 'amount', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmAward clone() => HoldEmAward()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmAward copyWith(void Function(HoldEmAward) updates) =>
      super.copyWith((message) => updates(message as HoldEmAward))
          as HoldEmAward;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmAward create() => HoldEmAward._();
  HoldEmAward createEmptyInstance() => create();
  static $pb.PbList<HoldEmAward> createRepeated() => $pb.PbList<HoldEmAward>();
  @$core.pragma('dart2js:noInline')
  static HoldEmAward getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmAward>(create);
  static HoldEmAward? _defaultInstance;

  /// The seat receiving the award (1-based).
  @$pb.TagNumber(1)
  $core.int get seat => $_getIZ(0);
  @$pb.TagNumber(1)
  set seat($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSeat() => $_has(0);
  @$pb.TagNumber(1)
  void clearSeat() => clearField(1);

  /// The chips awarded.
  @$pb.TagNumber(2)
  $fixnum.Int64 get amount => $_getI64(1);
  @$pb.TagNumber(2)
  set amount($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasAmount() => $_has(1);
  @$pb.TagNumber(2)
  void clearAmount() => clearField(2);
}

/// The Hold'em view for one seat: its own hand, the public state, the
/// legal actions with their ranges, and the showdown result once the hand
/// is complete. Burn cards stay hidden; folded and mucked hands show only
/// to their owner. All chip fields are integral (`uint64`); ProtoJSON
/// encodes 64-bit numbers as strings.
class HoldEmView extends $pb.GeneratedMessage {
  factory HoldEmView({
    HoldEmPhase? phase,
    $core.int? buttonSeat,
    $core.int? smallBlindSeat,
    $core.int? bigBlindSeat,
    $core.int? turnSeat,
    $fixnum.Int64? currentBet,
    $fixnum.Int64? lastFullRaise,
    $fixnum.Int64? smallBlind,
    $fixnum.Int64? bigBlind,
    $core.Iterable<$1.Card>? board,
    $core.Iterable<$1.Card>? ownCards,
    $core.Iterable<Pot>? pots,
    $core.Iterable<HoldEmLegalAction>? legalActions,
    $core.Iterable<$1.MemberAmount>? streetCommitments,
    $core.Iterable<HoldEmReveal>? reveals,
    $core.Iterable<HoldEmAward>? awards,
    $core.int? foldWinSeat,
  }) {
    final $result = create();
    if (phase != null) {
      $result.phase = phase;
    }
    if (buttonSeat != null) {
      $result.buttonSeat = buttonSeat;
    }
    if (smallBlindSeat != null) {
      $result.smallBlindSeat = smallBlindSeat;
    }
    if (bigBlindSeat != null) {
      $result.bigBlindSeat = bigBlindSeat;
    }
    if (turnSeat != null) {
      $result.turnSeat = turnSeat;
    }
    if (currentBet != null) {
      $result.currentBet = currentBet;
    }
    if (lastFullRaise != null) {
      $result.lastFullRaise = lastFullRaise;
    }
    if (smallBlind != null) {
      $result.smallBlind = smallBlind;
    }
    if (bigBlind != null) {
      $result.bigBlind = bigBlind;
    }
    if (board != null) {
      $result.board.addAll(board);
    }
    if (ownCards != null) {
      $result.ownCards.addAll(ownCards);
    }
    if (pots != null) {
      $result.pots.addAll(pots);
    }
    if (legalActions != null) {
      $result.legalActions.addAll(legalActions);
    }
    if (streetCommitments != null) {
      $result.streetCommitments.addAll(streetCommitments);
    }
    if (reveals != null) {
      $result.reveals.addAll(reveals);
    }
    if (awards != null) {
      $result.awards.addAll(awards);
    }
    if (foldWinSeat != null) {
      $result.foldWinSeat = foldWinSeat;
    }
    return $result;
  }
  HoldEmView._() : super();
  factory HoldEmView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<HoldEmPhase>(1, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: HoldEmPhase.HOLD_EM_PHASE_UNSPECIFIED,
        valueOf: HoldEmPhase.valueOf,
        enumValues: HoldEmPhase.values)
    ..a<$core.int>(2, _omitFieldNames ? '' : 'buttonSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(
        3, _omitFieldNames ? '' : 'smallBlindSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(
        4, _omitFieldNames ? '' : 'bigBlindSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(5, _omitFieldNames ? '' : 'turnSeat', $pb.PbFieldType.OU3)
    ..a<$fixnum.Int64>(
        6, _omitFieldNames ? '' : 'currentBet', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        7, _omitFieldNames ? '' : 'lastFullRaise', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        8, _omitFieldNames ? '' : 'smallBlind', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        9, _omitFieldNames ? '' : 'bigBlind', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..pc<$1.Card>(10, _omitFieldNames ? '' : 'board', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..pc<$1.Card>(11, _omitFieldNames ? '' : 'ownCards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..pc<Pot>(12, _omitFieldNames ? '' : 'pots', $pb.PbFieldType.PM,
        subBuilder: Pot.create)
    ..pc<HoldEmLegalAction>(
        13, _omitFieldNames ? '' : 'legalActions', $pb.PbFieldType.PM,
        subBuilder: HoldEmLegalAction.create)
    ..pc<$1.MemberAmount>(
        14, _omitFieldNames ? '' : 'streetCommitments', $pb.PbFieldType.PM,
        subBuilder: $1.MemberAmount.create)
    ..pc<HoldEmReveal>(15, _omitFieldNames ? '' : 'reveals', $pb.PbFieldType.PM,
        subBuilder: HoldEmReveal.create)
    ..pc<HoldEmAward>(16, _omitFieldNames ? '' : 'awards', $pb.PbFieldType.PM,
        subBuilder: HoldEmAward.create)
    ..a<$core.int>(
        17, _omitFieldNames ? '' : 'foldWinSeat', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmView clone() => HoldEmView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmView copyWith(void Function(HoldEmView) updates) =>
      super.copyWith((message) => updates(message as HoldEmView)) as HoldEmView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmView create() => HoldEmView._();
  HoldEmView createEmptyInstance() => create();
  static $pb.PbList<HoldEmView> createRepeated() => $pb.PbList<HoldEmView>();
  @$core.pragma('dart2js:noInline')
  static HoldEmView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmView>(create);
  static HoldEmView? _defaultInstance;

  /// The hand's phase.
  @$pb.TagNumber(1)
  HoldEmPhase get phase => $_getN(0);
  @$pb.TagNumber(1)
  set phase(HoldEmPhase v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPhase() => $_has(0);
  @$pb.TagNumber(1)
  void clearPhase() => clearField(1);

  /// Seats are 1-based; 0 means no seat (turn while a street closes or
  /// the hand is complete; fold-win winner at showdown).
  @$pb.TagNumber(2)
  $core.int get buttonSeat => $_getIZ(1);
  @$pb.TagNumber(2)
  set buttonSeat($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasButtonSeat() => $_has(1);
  @$pb.TagNumber(2)
  void clearButtonSeat() => clearField(2);

  /// The small blind seat (1-based).
  @$pb.TagNumber(3)
  $core.int get smallBlindSeat => $_getIZ(2);
  @$pb.TagNumber(3)
  set smallBlindSeat($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasSmallBlindSeat() => $_has(2);
  @$pb.TagNumber(3)
  void clearSmallBlindSeat() => clearField(3);

  /// The big blind seat (1-based).
  @$pb.TagNumber(4)
  $core.int get bigBlindSeat => $_getIZ(3);
  @$pb.TagNumber(4)
  set bigBlindSeat($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasBigBlindSeat() => $_has(3);
  @$pb.TagNumber(4)
  void clearBigBlindSeat() => clearField(4);

  /// The seat whose turn it is.
  @$pb.TagNumber(5)
  $core.int get turnSeat => $_getIZ(4);
  @$pb.TagNumber(5)
  set turnSeat($core.int v) {
    $_setUnsignedInt32(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasTurnSeat() => $_has(4);
  @$pb.TagNumber(5)
  void clearTurnSeat() => clearField(5);

  /// The current bet to call on this street, in chips.
  @$pb.TagNumber(6)
  $fixnum.Int64 get currentBet => $_getI64(5);
  @$pb.TagNumber(6)
  set currentBet($fixnum.Int64 v) {
    $_setInt64(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasCurrentBet() => $_has(5);
  @$pb.TagNumber(6)
  void clearCurrentBet() => clearField(6);

  /// The size of the last full raise, in chips.
  @$pb.TagNumber(7)
  $fixnum.Int64 get lastFullRaise => $_getI64(6);
  @$pb.TagNumber(7)
  set lastFullRaise($fixnum.Int64 v) {
    $_setInt64(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasLastFullRaise() => $_has(6);
  @$pb.TagNumber(7)
  void clearLastFullRaise() => clearField(7);

  /// The small blind for this run, in chips.
  @$pb.TagNumber(8)
  $fixnum.Int64 get smallBlind => $_getI64(7);
  @$pb.TagNumber(8)
  set smallBlind($fixnum.Int64 v) {
    $_setInt64(7, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasSmallBlind() => $_has(7);
  @$pb.TagNumber(8)
  void clearSmallBlind() => clearField(8);

  /// The big blind for this run, in chips.
  @$pb.TagNumber(9)
  $fixnum.Int64 get bigBlind => $_getI64(8);
  @$pb.TagNumber(9)
  set bigBlind($fixnum.Int64 v) {
    $_setInt64(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasBigBlind() => $_has(8);
  @$pb.TagNumber(9)
  void clearBigBlind() => clearField(9);

  /// Community cards, in deal order.
  @$pb.TagNumber(10)
  $core.List<$1.Card> get board => $_getList(9);

  /// The viewer's own hole cards.
  @$pb.TagNumber(11)
  $core.List<$1.Card> get ownCards => $_getList(10);

  /// Main and side pots as they stand (amounts and eligible seats only
  /// mid-hand; the uncalled excess is not in any pot).
  @$pb.TagNumber(12)
  $core.List<Pot> get pots => $_getList(11);

  /// Legal actions for the viewing seat, with their ranges.
  @$pb.TagNumber(13)
  $core.List<HoldEmLegalAction> get legalActions => $_getList(12);

  /// Current-street commitments by member, including paid blinds.
  @$pb.TagNumber(14)
  $core.List<$1.MemberAmount> get streetCommitments => $_getList(13);

  /// Showdown reveals, in show order; empty while the hand is in play.
  @$pb.TagNumber(15)
  $core.List<HoldEmReveal> get reveals => $_getList(14);

  /// Settlement awards; empty while the hand is in play.
  @$pb.TagNumber(16)
  $core.List<HoldEmAward> get awards => $_getList(15);

  /// The fold-win winner, when the hand ended by fold win; 0 otherwise.
  @$pb.TagNumber(17)
  $core.int get foldWinSeat => $_getIZ(16);
  @$pb.TagNumber(17)
  set foldWinSeat($core.int v) {
    $_setUnsignedInt32(16, v);
  }

  @$pb.TagNumber(17)
  $core.bool hasFoldWinSeat() => $_has(16);
  @$pb.TagNumber(17)
  void clearFoldWinSeat() => clearField(17);
}

enum HoldEmCommand_Action { check_1, call, wagerTo, fold, allIn, notSet }

/// One Texas Hold'em turn action. Exactly one variant is set.
class HoldEmCommand extends $pb.GeneratedMessage {
  factory HoldEmCommand({
    $1.Empty? check_1,
    $1.Empty? call,
    $fixnum.Int64? wagerTo,
    $1.Empty? fold,
    $1.Empty? allIn,
  }) {
    final $result = create();
    if (check_1 != null) {
      $result.check_1 = check_1;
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
    return $result;
  }
  HoldEmCommand._() : super();
  factory HoldEmCommand.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HoldEmCommand.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, HoldEmCommand_Action>
      _HoldEmCommand_ActionByTag = {
    1: HoldEmCommand_Action.check_1,
    2: HoldEmCommand_Action.call,
    3: HoldEmCommand_Action.wagerTo,
    4: HoldEmCommand_Action.fold,
    5: HoldEmCommand_Action.allIn,
    0: HoldEmCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HoldEmCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4, 5])
    ..aOM<$1.Empty>(1, _omitFieldNames ? '' : 'check',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(2, _omitFieldNames ? '' : 'call',
        subBuilder: $1.Empty.create)
    ..a<$fixnum.Int64>(3, _omitFieldNames ? '' : 'wagerTo', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$1.Empty>(4, _omitFieldNames ? '' : 'fold',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(5, _omitFieldNames ? '' : 'allIn',
        subBuilder: $1.Empty.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HoldEmCommand clone() => HoldEmCommand()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HoldEmCommand copyWith(void Function(HoldEmCommand) updates) =>
      super.copyWith((message) => updates(message as HoldEmCommand))
          as HoldEmCommand;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HoldEmCommand create() => HoldEmCommand._();
  HoldEmCommand createEmptyInstance() => create();
  static $pb.PbList<HoldEmCommand> createRepeated() =>
      $pb.PbList<HoldEmCommand>();
  @$core.pragma('dart2js:noInline')
  static HoldEmCommand getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HoldEmCommand>(create);
  static HoldEmCommand? _defaultInstance;

  HoldEmCommand_Action whichAction() =>
      _HoldEmCommand_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Check: pass without putting chips in.
  @$pb.TagNumber(1)
  $1.Empty get check_1 => $_getN(0);
  @$pb.TagNumber(1)
  set check_1($1.Empty v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCheck_1() => $_has(0);
  @$pb.TagNumber(1)
  void clearCheck_1() => clearField(1);
  @$pb.TagNumber(1)
  $1.Empty ensureCheck_1() => $_ensure(0);

  /// Call: match the current bet.
  @$pb.TagNumber(2)
  $1.Empty get call => $_getN(1);
  @$pb.TagNumber(2)
  set call($1.Empty v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCall() => $_has(1);
  @$pb.TagNumber(2)
  void clearCall() => clearField(2);
  @$pb.TagNumber(2)
  $1.Empty ensureCall() => $_ensure(1);

  /// Total chips committed by this player on the current street.
  @$pb.TagNumber(3)
  $fixnum.Int64 get wagerTo => $_getI64(2);
  @$pb.TagNumber(3)
  set wagerTo($fixnum.Int64 v) {
    $_setInt64(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasWagerTo() => $_has(2);
  @$pb.TagNumber(3)
  void clearWagerTo() => clearField(3);

  /// Fold: give up the hand.
  @$pb.TagNumber(4)
  $1.Empty get fold => $_getN(3);
  @$pb.TagNumber(4)
  set fold($1.Empty v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasFold() => $_has(3);
  @$pb.TagNumber(4)
  void clearFold() => clearField(4);
  @$pb.TagNumber(4)
  $1.Empty ensureFold() => $_ensure(3);

  /// Go all-in: commit the whole remaining stack.
  @$pb.TagNumber(5)
  $1.Empty get allIn => $_getN(4);
  @$pb.TagNumber(5)
  set allIn($1.Empty v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasAllIn() => $_has(4);
  @$pb.TagNumber(5)
  void clearAllIn() => clearField(5);
  @$pb.TagNumber(5)
  $1.Empty ensureAllIn() => $_ensure(4);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
