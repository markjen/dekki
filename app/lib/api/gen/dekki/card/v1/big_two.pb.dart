//
//  Generated code. Do not modify.
//  source: dekki/card/v1/big_two.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

import 'big_two.pbenum.dart';
import 'common.pb.dart' as $1;

export 'big_two.pbenum.dart';

/// Rule settings for a Big Two run (docs/rules/big-two.md).
/// Official defaults (both false): 3♦ opens hand 1, the previous hand's
/// 1st-place finisher leads hands 2 and later with any legal combination,
/// and play continues to a full finishing order.
class BigTwoRules extends $pb.GeneratedMessage {
  factory BigTwoRules({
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
  BigTwoRules._() : super();
  factory BigTwoRules.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BigTwoRules.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BigTwoRules',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOB(1, _omitFieldNames ? '' : 'threeDiamondsEveryHand')
    ..aOB(2, _omitFieldNames ? '' : 'stopOnFirstOut')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BigTwoRules clone() => BigTwoRules()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BigTwoRules copyWith(void Function(BigTwoRules) updates) =>
      super.copyWith((message) => updates(message as BigTwoRules))
          as BigTwoRules;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BigTwoRules create() => BigTwoRules._();
  BigTwoRules createEmptyInstance() => create();
  static $pb.PbList<BigTwoRules> createRepeated() => $pb.PbList<BigTwoRules>();
  @$core.pragma('dart2js:noInline')
  static BigTwoRules getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BigTwoRules>(create);
  static BigTwoRules? _defaultInstance;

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

  /// When true, the hand stops as soon as the first player goes out and
  /// the remaining three players are ranked by cards left (fewest first,
  /// ties broken by seat order). Official default: false (play continues
  /// to a full finishing order).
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

enum BigTwoCommand_Action { playCards, passTurn, notSet }

/// A Big Two command: play a combination or pass the turn.
class BigTwoCommand extends $pb.GeneratedMessage {
  factory BigTwoCommand({
    $1.CardList? playCards,
    $1.Empty? passTurn,
  }) {
    final $result = create();
    if (playCards != null) {
      $result.playCards = playCards;
    }
    if (passTurn != null) {
      $result.passTurn = passTurn;
    }
    return $result;
  }
  BigTwoCommand._() : super();
  factory BigTwoCommand.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BigTwoCommand.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, BigTwoCommand_Action>
      _BigTwoCommand_ActionByTag = {
    1: BigTwoCommand_Action.playCards,
    2: BigTwoCommand_Action.passTurn,
    0: BigTwoCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BigTwoCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2])
    ..aOM<$1.CardList>(1, _omitFieldNames ? '' : 'playCards',
        subBuilder: $1.CardList.create)
    ..aOM<$1.Empty>(2, _omitFieldNames ? '' : 'passTurn',
        subBuilder: $1.Empty.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BigTwoCommand clone() => BigTwoCommand()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BigTwoCommand copyWith(void Function(BigTwoCommand) updates) =>
      super.copyWith((message) => updates(message as BigTwoCommand))
          as BigTwoCommand;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BigTwoCommand create() => BigTwoCommand._();
  BigTwoCommand createEmptyInstance() => create();
  static $pb.PbList<BigTwoCommand> createRepeated() =>
      $pb.PbList<BigTwoCommand>();
  @$core.pragma('dart2js:noInline')
  static BigTwoCommand getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BigTwoCommand>(create);
  static BigTwoCommand? _defaultInstance;

  BigTwoCommand_Action whichAction() =>
      _BigTwoCommand_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Play a legal combination from hand.
  @$pb.TagNumber(1)
  $1.CardList get playCards => $_getN(0);
  @$pb.TagNumber(1)
  set playCards($1.CardList v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPlayCards() => $_has(0);
  @$pb.TagNumber(1)
  void clearPlayCards() => clearField(1);
  @$pb.TagNumber(1)
  $1.CardList ensurePlayCards() => $_ensure(0);

  /// Pass the turn; not allowed on a fresh lead.
  @$pb.TagNumber(2)
  $1.Empty get passTurn => $_getN(1);
  @$pb.TagNumber(2)
  set passTurn($1.Empty v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPassTurn() => $_has(1);
  @$pb.TagNumber(2)
  void clearPassTurn() => clearField(2);
  @$pb.TagNumber(2)
  $1.Empty ensurePassTurn() => $_ensure(1);
}

/// A rank-pattern group in a hand (docs/ui-design.md, "Big Two: group by
/// rank pattern, not by legal play"). Patterns, not legal plays: grouping
/// never plays a card.
class BigTwoPatternGroup extends $pb.GeneratedMessage {
  factory BigTwoPatternGroup({
    BigTwoCombination? kind,
    $core.Iterable<$1.CardList>? options,
  }) {
    final $result = create();
    if (kind != null) {
      $result.kind = kind;
    }
    if (options != null) {
      $result.options.addAll(options);
    }
    return $result;
  }
  BigTwoPatternGroup._() : super();
  factory BigTwoPatternGroup.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BigTwoPatternGroup.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BigTwoPatternGroup',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<BigTwoCombination>(1, _omitFieldNames ? '' : 'kind', $pb.PbFieldType.OE,
        defaultOrMaker: BigTwoCombination.BIG_TWO_COMBINATION_UNSPECIFIED,
        valueOf: BigTwoCombination.valueOf,
        enumValues: BigTwoCombination.values)
    ..pc<$1.CardList>(2, _omitFieldNames ? '' : 'options', $pb.PbFieldType.PM,
        subBuilder: $1.CardList.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BigTwoPatternGroup clone() => BigTwoPatternGroup()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BigTwoPatternGroup copyWith(void Function(BigTwoPatternGroup) updates) =>
      super.copyWith((message) => updates(message as BigTwoPatternGroup))
          as BigTwoPatternGroup;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BigTwoPatternGroup create() => BigTwoPatternGroup._();
  BigTwoPatternGroup createEmptyInstance() => create();
  static $pb.PbList<BigTwoPatternGroup> createRepeated() =>
      $pb.PbList<BigTwoPatternGroup>();
  @$core.pragma('dart2js:noInline')
  static BigTwoPatternGroup getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BigTwoPatternGroup>(create);
  static BigTwoPatternGroup? _defaultInstance;

  /// Only PAIR, TRIPLE, FOUR_OF_A_KIND and STRAIGHT occur as patterns.
  @$pb.TagNumber(1)
  BigTwoCombination get kind => $_getN(0);
  @$pb.TagNumber(1)
  set kind(BigTwoCombination v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasKind() => $_has(0);
  @$pb.TagNumber(1)
  void clearKind() => clearField(1);

  /// Every concrete card set realizing the pattern. For example, straight
  /// 8-Q has two options when the hand holds both 8 of hearts and 8 of
  /// spades.
  @$pb.TagNumber(2)
  $core.List<$1.CardList> get options => $_getList(1);
}

/// The Big Two view of one hand, for the acting seat's client. Seats are
/// numbered 0-3.
class BigTwoView extends $pb.GeneratedMessage {
  factory BigTwoView({
    $1.CardList? currentPlay,
    $core.int? currentOwnerSeat,
    $core.Iterable<$core.int>? passedSeats,
    $core.int? turnSeat,
    $core.Iterable<$core.int>? finishOrder,
    $core.Iterable<$core.int>? cardsLeft,
    $core.bool? handComplete,
    $core.Iterable<BigTwoPatternGroup>? patternGroups,
    $core.bool? openingCardRequired,
  }) {
    final $result = create();
    if (currentPlay != null) {
      $result.currentPlay = currentPlay;
    }
    if (currentOwnerSeat != null) {
      $result.currentOwnerSeat = currentOwnerSeat;
    }
    if (passedSeats != null) {
      $result.passedSeats.addAll(passedSeats);
    }
    if (turnSeat != null) {
      $result.turnSeat = turnSeat;
    }
    if (finishOrder != null) {
      $result.finishOrder.addAll(finishOrder);
    }
    if (cardsLeft != null) {
      $result.cardsLeft.addAll(cardsLeft);
    }
    if (handComplete != null) {
      $result.handComplete = handComplete;
    }
    if (patternGroups != null) {
      $result.patternGroups.addAll(patternGroups);
    }
    if (openingCardRequired != null) {
      $result.openingCardRequired = openingCardRequired;
    }
    return $result;
  }
  BigTwoView._() : super();
  factory BigTwoView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory BigTwoView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'BigTwoView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<$1.CardList>(1, _omitFieldNames ? '' : 'currentPlay',
        subBuilder: $1.CardList.create)
    ..a<$core.int>(
        2, _omitFieldNames ? '' : 'currentOwnerSeat', $pb.PbFieldType.OU3)
    ..p<$core.int>(3, _omitFieldNames ? '' : 'passedSeats', $pb.PbFieldType.KU3)
    ..a<$core.int>(4, _omitFieldNames ? '' : 'turnSeat', $pb.PbFieldType.OU3)
    ..p<$core.int>(5, _omitFieldNames ? '' : 'finishOrder', $pb.PbFieldType.KU3)
    ..p<$core.int>(6, _omitFieldNames ? '' : 'cardsLeft', $pb.PbFieldType.KU3)
    ..aOB(7, _omitFieldNames ? '' : 'handComplete')
    ..pc<BigTwoPatternGroup>(
        8, _omitFieldNames ? '' : 'patternGroups', $pb.PbFieldType.PM,
        subBuilder: BigTwoPatternGroup.create)
    ..aOB(9, _omitFieldNames ? '' : 'openingCardRequired')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  BigTwoView clone() => BigTwoView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  BigTwoView copyWith(void Function(BigTwoView) updates) =>
      super.copyWith((message) => updates(message as BigTwoView)) as BigTwoView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static BigTwoView create() => BigTwoView._();
  BigTwoView createEmptyInstance() => create();
  static $pb.PbList<BigTwoView> createRepeated() => $pb.PbList<BigTwoView>();
  @$core.pragma('dart2js:noInline')
  static BigTwoView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<BigTwoView>(create);
  static BigTwoView? _defaultInstance;

  /// The combination on the table; empty on a fresh lead.
  @$pb.TagNumber(1)
  $1.CardList get currentPlay => $_getN(0);
  @$pb.TagNumber(1)
  set currentPlay($1.CardList v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCurrentPlay() => $_has(0);
  @$pb.TagNumber(1)
  void clearCurrentPlay() => clearField(1);
  @$pb.TagNumber(1)
  $1.CardList ensureCurrentPlay() => $_ensure(0);

  /// The seat that played current_play; absent on a fresh lead.
  @$pb.TagNumber(2)
  $core.int get currentOwnerSeat => $_getIZ(1);
  @$pb.TagNumber(2)
  set currentOwnerSeat($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCurrentOwnerSeat() => $_has(1);
  @$pb.TagNumber(2)
  void clearCurrentOwnerSeat() => clearField(2);

  /// The seats that passed on the current combination.
  @$pb.TagNumber(3)
  $core.List<$core.int> get passedSeats => $_getList(2);

  /// The seat whose turn it is.
  @$pb.TagNumber(4)
  $core.int get turnSeat => $_getIZ(3);
  @$pb.TagNumber(4)
  set turnSeat($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasTurnSeat() => $_has(3);
  @$pb.TagNumber(4)
  void clearTurnSeat() => clearField(4);

  /// The seats that have finished, in finish order.
  @$pb.TagNumber(5)
  $core.List<$core.int> get finishOrder => $_getList(4);

  /// Cards left per seat, in seat order.
  @$pb.TagNumber(6)
  $core.List<$core.int> get cardsLeft => $_getList(5);

  /// True once the hand has a full finishing order.
  @$pb.TagNumber(7)
  $core.bool get handComplete => $_getBF(6);
  @$pb.TagNumber(7)
  set handComplete($core.bool v) {
    $_setBool(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasHandComplete() => $_has(6);
  @$pb.TagNumber(7)
  void clearHandComplete() => clearField(7);

  /// Rank-pattern groups in the viewer's hand.
  @$pb.TagNumber(8)
  $core.List<BigTwoPatternGroup> get patternGroups => $_getList(7);

  /// True while hand 1's opening play must still contain the 3 of diamonds.
  @$pb.TagNumber(9)
  $core.bool get openingCardRequired => $_getBF(8);
  @$pb.TagNumber(9)
  set openingCardRequired($core.bool v) {
    $_setBool(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasOpeningCardRequired() => $_has(8);
  @$pb.TagNumber(9)
  void clearOpeningCardRequired() => clearField(9);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
