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

class HoldEmRules extends $pb.GeneratedMessage {
  factory HoldEmRules({
    $fixnum.Int64? smallBlind,
    $fixnum.Int64? bigBlind,
  }) {
    final $result = create();
    if (smallBlind != null) {
      $result.smallBlind = smallBlind;
    }
    if (bigBlind != null) {
      $result.bigBlind = bigBlind;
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
}

class Pot extends $pb.GeneratedMessage {
  factory Pot({
    $fixnum.Int64? amount,
    $core.Iterable<$core.String>? eligibleMemberIds,
  }) {
    final $result = create();
    if (amount != null) {
      $result.amount = amount;
    }
    if (eligibleMemberIds != null) {
      $result.eligibleMemberIds.addAll(eligibleMemberIds);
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

  @$pb.TagNumber(2)
  $core.List<$core.String> get eligibleMemberIds => $_getList(1);
}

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
  BetKind get kind => $_getN(1);
  @$pb.TagNumber(2)
  set kind(BetKind v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasKind() => $_has(1);
  @$pb.TagNumber(2)
  void clearKind() => clearField(2);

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

enum HoldEmCommand_Action { check_1, call, wagerTo, fold, allIn, notSet }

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
