//
//  Generated code. Do not modify.
//  source: dekki/card/v1/hearts.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

import 'common.pb.dart' as $1;
import 'common.pbenum.dart' as $1;
import 'hearts.pbenum.dart';

export 'hearts.pbenum.dart';

/// Hearts rules, version 1 (see docs/rules/hearts.md).
class HeartsRules extends $pb.GeneratedMessage {
  factory HeartsRules({
    $core.int? targetScore,
  }) {
    final $result = create();
    if (targetScore != null) {
      $result.targetScore = targetScore;
    }
    return $result;
  }
  HeartsRules._() : super();
  factory HeartsRules.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HeartsRules.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HeartsRules',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'targetScore', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HeartsRules clone() => HeartsRules()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HeartsRules copyWith(void Function(HeartsRules) updates) =>
      super.copyWith((message) => updates(message as HeartsRules))
          as HeartsRules;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HeartsRules create() => HeartsRules._();
  HeartsRules createEmptyInstance() => create();
  static $pb.PbList<HeartsRules> createRepeated() => $pb.PbList<HeartsRules>();
  @$core.pragma('dart2js:noInline')
  static HeartsRules getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HeartsRules>(create);
  static HeartsRules? _defaultInstance;

  /// The match target score. 0 means the default of 100.
  @$pb.TagNumber(1)
  $core.int get targetScore => $_getIZ(0);
  @$pb.TagNumber(1)
  set targetScore($core.int v) {
    $_setUnsignedInt32(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasTargetScore() => $_has(0);
  @$pb.TagNumber(1)
  void clearTargetScore() => clearField(1);
}

enum HeartsCommand_Action { passCards, playCard, notSet }

/// One Hearts turn action. Exactly one variant is set.
class HeartsCommand extends $pb.GeneratedMessage {
  factory HeartsCommand({
    $1.CardList? passCards,
    $1.Card? playCard,
  }) {
    final $result = create();
    if (passCards != null) {
      $result.passCards = passCards;
    }
    if (playCard != null) {
      $result.playCard = playCard;
    }
    return $result;
  }
  HeartsCommand._() : super();
  factory HeartsCommand.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HeartsCommand.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, HeartsCommand_Action>
      _HeartsCommand_ActionByTag = {
    1: HeartsCommand_Action.passCards,
    2: HeartsCommand_Action.playCard,
    0: HeartsCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HeartsCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2])
    ..aOM<$1.CardList>(1, _omitFieldNames ? '' : 'passCards',
        subBuilder: $1.CardList.create)
    ..aOM<$1.Card>(2, _omitFieldNames ? '' : 'playCard',
        subBuilder: $1.Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HeartsCommand clone() => HeartsCommand()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HeartsCommand copyWith(void Function(HeartsCommand) updates) =>
      super.copyWith((message) => updates(message as HeartsCommand))
          as HeartsCommand;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HeartsCommand create() => HeartsCommand._();
  HeartsCommand createEmptyInstance() => create();
  static $pb.PbList<HeartsCommand> createRepeated() =>
      $pb.PbList<HeartsCommand>();
  @$core.pragma('dart2js:noInline')
  static HeartsCommand getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HeartsCommand>(create);
  static HeartsCommand? _defaultInstance;

  HeartsCommand_Action whichAction() =>
      _HeartsCommand_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Pass exactly three cards, during the passing phase.
  @$pb.TagNumber(1)
  $1.CardList get passCards => $_getN(0);
  @$pb.TagNumber(1)
  set passCards($1.CardList v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPassCards() => $_has(0);
  @$pb.TagNumber(1)
  void clearPassCards() => clearField(1);
  @$pb.TagNumber(1)
  $1.CardList ensurePassCards() => $_ensure(0);

  /// Play one card to the current trick.
  @$pb.TagNumber(2)
  $1.Card get playCard => $_getN(1);
  @$pb.TagNumber(2)
  set playCard($1.Card v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPlayCard() => $_has(1);
  @$pb.TagNumber(2)
  void clearPlayCard() => clearField(2);
  @$pb.TagNumber(2)
  $1.Card ensurePlayCard() => $_ensure(1);
}

/// Per-card legality for the viewer's hand.
class HeartsCardLegality extends $pb.GeneratedMessage {
  factory HeartsCardLegality({
    $1.Card? card,
    $core.bool? legal,
    HeartsIllegalReason? illegalReason,
    $1.Suit? ledSuit,
    $core.String? explanation,
  }) {
    final $result = create();
    if (card != null) {
      $result.card = card;
    }
    if (legal != null) {
      $result.legal = legal;
    }
    if (illegalReason != null) {
      $result.illegalReason = illegalReason;
    }
    if (ledSuit != null) {
      $result.ledSuit = ledSuit;
    }
    if (explanation != null) {
      $result.explanation = explanation;
    }
    return $result;
  }
  HeartsCardLegality._() : super();
  factory HeartsCardLegality.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HeartsCardLegality.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HeartsCardLegality',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<$1.Card>(1, _omitFieldNames ? '' : 'card', subBuilder: $1.Card.create)
    ..aOB(2, _omitFieldNames ? '' : 'legal')
    ..e<HeartsIllegalReason>(
        3, _omitFieldNames ? '' : 'illegalReason', $pb.PbFieldType.OE,
        defaultOrMaker: HeartsIllegalReason.HEARTS_ILLEGAL_REASON_UNSPECIFIED,
        valueOf: HeartsIllegalReason.valueOf,
        enumValues: HeartsIllegalReason.values)
    ..e<$1.Suit>(4, _omitFieldNames ? '' : 'ledSuit', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Suit.SUIT_UNSPECIFIED,
        valueOf: $1.Suit.valueOf,
        enumValues: $1.Suit.values)
    ..aOS(5, _omitFieldNames ? '' : 'explanation')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HeartsCardLegality clone() => HeartsCardLegality()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HeartsCardLegality copyWith(void Function(HeartsCardLegality) updates) =>
      super.copyWith((message) => updates(message as HeartsCardLegality))
          as HeartsCardLegality;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HeartsCardLegality create() => HeartsCardLegality._();
  HeartsCardLegality createEmptyInstance() => create();
  static $pb.PbList<HeartsCardLegality> createRepeated() =>
      $pb.PbList<HeartsCardLegality>();
  @$core.pragma('dart2js:noInline')
  static HeartsCardLegality getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HeartsCardLegality>(create);
  static HeartsCardLegality? _defaultInstance;

  /// The card this legality is about.
  @$pb.TagNumber(1)
  $1.Card get card => $_getN(0);
  @$pb.TagNumber(1)
  set card($1.Card v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCard() => $_has(0);
  @$pb.TagNumber(1)
  void clearCard() => clearField(1);
  @$pb.TagNumber(1)
  $1.Card ensureCard() => $_ensure(0);

  /// Whether the card may be played (or passed) now.
  @$pb.TagNumber(2)
  $core.bool get legal => $_getBF(1);
  @$pb.TagNumber(2)
  set legal($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasLegal() => $_has(1);
  @$pb.TagNumber(2)
  void clearLegal() => clearField(2);

  /// UNSPECIFIED when legal.
  @$pb.TagNumber(3)
  HeartsIllegalReason get illegalReason => $_getN(2);
  @$pb.TagNumber(3)
  set illegalReason(HeartsIllegalReason v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasIllegalReason() => $_has(2);
  @$pb.TagNumber(3)
  void clearIllegalReason() => clearField(3);

  /// The suit to follow; set only when illegal_reason is MUST_FOLLOW_SUIT.
  @$pb.TagNumber(4)
  $1.Suit get ledSuit => $_getN(3);
  @$pb.TagNumber(4)
  set ledSuit($1.Suit v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasLedSuit() => $_has(3);
  @$pb.TagNumber(4)
  void clearLedSuit() => clearField(4);

  /// Human-readable explanation, e.g. "Must follow ♦".
  @$pb.TagNumber(5)
  $core.String get explanation => $_getSZ(4);
  @$pb.TagNumber(5)
  set explanation($core.String v) {
    $_setString(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasExplanation() => $_has(4);
  @$pb.TagNumber(5)
  void clearExplanation() => clearField(5);
}

/// One play in the current trick.
class HeartsTrickCard extends $pb.GeneratedMessage {
  factory HeartsTrickCard({
    $core.int? seat,
    $1.Card? card,
  }) {
    final $result = create();
    if (seat != null) {
      $result.seat = seat;
    }
    if (card != null) {
      $result.card = card;
    }
    return $result;
  }
  HeartsTrickCard._() : super();
  factory HeartsTrickCard.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HeartsTrickCard.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HeartsTrickCard',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'seat', $pb.PbFieldType.OU3)
    ..aOM<$1.Card>(2, _omitFieldNames ? '' : 'card', subBuilder: $1.Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HeartsTrickCard clone() => HeartsTrickCard()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HeartsTrickCard copyWith(void Function(HeartsTrickCard) updates) =>
      super.copyWith((message) => updates(message as HeartsTrickCard))
          as HeartsTrickCard;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HeartsTrickCard create() => HeartsTrickCard._();
  HeartsTrickCard createEmptyInstance() => create();
  static $pb.PbList<HeartsTrickCard> createRepeated() =>
      $pb.PbList<HeartsTrickCard>();
  @$core.pragma('dart2js:noInline')
  static HeartsTrickCard getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HeartsTrickCard>(create);
  static HeartsTrickCard? _defaultInstance;

  /// Seat number, 1 through 4.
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

  /// The card played.
  @$pb.TagNumber(2)
  $1.Card get card => $_getN(1);
  @$pb.TagNumber(2)
  set card($1.Card v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCard() => $_has(1);
  @$pb.TagNumber(2)
  void clearCard() => clearField(2);
  @$pb.TagNumber(2)
  $1.Card ensureCard() => $_ensure(1);
}

/// The Hearts view for one viewer: their own hand, the public trick,
/// scores, and per-card legality. Other seats' hands and the faces of
/// won tricks are never included.
class HeartsView extends $pb.GeneratedMessage {
  factory HeartsView({
    HeartsPhase? phase,
    HeartsPassDirection? passDirection,
    $core.int? handNumber,
    $core.Iterable<$core.int>? matchScores,
    $core.int? targetScore,
    $core.int? leaderSeat,
    $core.int? turnSeat,
    $core.Iterable<HeartsTrickCard>? trick,
    $core.int? trickNumber,
    $core.bool? heartsBroken,
    $core.Iterable<$1.Card>? hand,
    $core.Iterable<HeartsCardLegality>? cardLegality,
    $core.Iterable<$core.int>? handSizes,
    $core.Iterable<$core.int>? takenPoints,
    $core.Iterable<$core.int>? takenCounts,
    $core.Iterable<$core.bool>? passed,
    $core.Iterable<$core.int>? handScores,
    $core.bool? matchOver,
    $core.Iterable<$core.int>? winners,
    $core.int? moonShooterSeat,
  }) {
    final $result = create();
    if (phase != null) {
      $result.phase = phase;
    }
    if (passDirection != null) {
      $result.passDirection = passDirection;
    }
    if (handNumber != null) {
      $result.handNumber = handNumber;
    }
    if (matchScores != null) {
      $result.matchScores.addAll(matchScores);
    }
    if (targetScore != null) {
      $result.targetScore = targetScore;
    }
    if (leaderSeat != null) {
      $result.leaderSeat = leaderSeat;
    }
    if (turnSeat != null) {
      $result.turnSeat = turnSeat;
    }
    if (trick != null) {
      $result.trick.addAll(trick);
    }
    if (trickNumber != null) {
      $result.trickNumber = trickNumber;
    }
    if (heartsBroken != null) {
      $result.heartsBroken = heartsBroken;
    }
    if (hand != null) {
      $result.hand.addAll(hand);
    }
    if (cardLegality != null) {
      $result.cardLegality.addAll(cardLegality);
    }
    if (handSizes != null) {
      $result.handSizes.addAll(handSizes);
    }
    if (takenPoints != null) {
      $result.takenPoints.addAll(takenPoints);
    }
    if (takenCounts != null) {
      $result.takenCounts.addAll(takenCounts);
    }
    if (passed != null) {
      $result.passed.addAll(passed);
    }
    if (handScores != null) {
      $result.handScores.addAll(handScores);
    }
    if (matchOver != null) {
      $result.matchOver = matchOver;
    }
    if (winners != null) {
      $result.winners.addAll(winners);
    }
    if (moonShooterSeat != null) {
      $result.moonShooterSeat = moonShooterSeat;
    }
    return $result;
  }
  HeartsView._() : super();
  factory HeartsView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HeartsView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HeartsView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<HeartsPhase>(1, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: HeartsPhase.HEARTS_PHASE_UNSPECIFIED,
        valueOf: HeartsPhase.valueOf,
        enumValues: HeartsPhase.values)
    ..e<HeartsPassDirection>(
        2, _omitFieldNames ? '' : 'passDirection', $pb.PbFieldType.OE,
        defaultOrMaker: HeartsPassDirection.HEARTS_PASS_DIRECTION_UNSPECIFIED,
        valueOf: HeartsPassDirection.valueOf,
        enumValues: HeartsPassDirection.values)
    ..a<$core.int>(3, _omitFieldNames ? '' : 'handNumber', $pb.PbFieldType.OU3)
    ..p<$core.int>(4, _omitFieldNames ? '' : 'matchScores', $pb.PbFieldType.KS3)
    ..a<$core.int>(5, _omitFieldNames ? '' : 'targetScore', $pb.PbFieldType.OU3)
    ..a<$core.int>(6, _omitFieldNames ? '' : 'leaderSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(7, _omitFieldNames ? '' : 'turnSeat', $pb.PbFieldType.OU3)
    ..pc<HeartsTrickCard>(8, _omitFieldNames ? '' : 'trick', $pb.PbFieldType.PM,
        subBuilder: HeartsTrickCard.create)
    ..a<$core.int>(9, _omitFieldNames ? '' : 'trickNumber', $pb.PbFieldType.OU3)
    ..aOB(10, _omitFieldNames ? '' : 'heartsBroken')
    ..pc<$1.Card>(11, _omitFieldNames ? '' : 'hand', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..pc<HeartsCardLegality>(
        12, _omitFieldNames ? '' : 'cardLegality', $pb.PbFieldType.PM,
        subBuilder: HeartsCardLegality.create)
    ..p<$core.int>(13, _omitFieldNames ? '' : 'handSizes', $pb.PbFieldType.KU3)
    ..p<$core.int>(
        14, _omitFieldNames ? '' : 'takenPoints', $pb.PbFieldType.KS3)
    ..p<$core.int>(
        15, _omitFieldNames ? '' : 'takenCounts', $pb.PbFieldType.KU3)
    ..p<$core.bool>(16, _omitFieldNames ? '' : 'passed', $pb.PbFieldType.KB)
    ..p<$core.int>(17, _omitFieldNames ? '' : 'handScores', $pb.PbFieldType.KS3)
    ..aOB(18, _omitFieldNames ? '' : 'matchOver')
    ..p<$core.int>(19, _omitFieldNames ? '' : 'winners', $pb.PbFieldType.KU3)
    ..a<$core.int>(
        20, _omitFieldNames ? '' : 'moonShooterSeat', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HeartsView clone() => HeartsView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HeartsView copyWith(void Function(HeartsView) updates) =>
      super.copyWith((message) => updates(message as HeartsView)) as HeartsView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HeartsView create() => HeartsView._();
  HeartsView createEmptyInstance() => create();
  static $pb.PbList<HeartsView> createRepeated() => $pb.PbList<HeartsView>();
  @$core.pragma('dart2js:noInline')
  static HeartsView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HeartsView>(create);
  static HeartsView? _defaultInstance;

  /// The hand's phase.
  @$pb.TagNumber(1)
  HeartsPhase get phase => $_getN(0);
  @$pb.TagNumber(1)
  set phase(HeartsPhase v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPhase() => $_has(0);
  @$pb.TagNumber(1)
  void clearPhase() => clearField(1);

  /// The pass direction for this hand.
  @$pb.TagNumber(2)
  HeartsPassDirection get passDirection => $_getN(1);
  @$pb.TagNumber(2)
  set passDirection(HeartsPassDirection v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPassDirection() => $_has(1);
  @$pb.TagNumber(2)
  void clearPassDirection() => clearField(2);

  /// The hand number within the match, starting at 1.
  @$pb.TagNumber(3)
  $core.int get handNumber => $_getIZ(2);
  @$pb.TagNumber(3)
  set handNumber($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHandNumber() => $_has(2);
  @$pb.TagNumber(3)
  void clearHandNumber() => clearField(3);

  /// Cumulative match scores, in seat order (including this hand once
  /// it completes).
  @$pb.TagNumber(4)
  $core.List<$core.int> get matchScores => $_getList(3);

  /// The match target score from HeartsRules (100 by default).
  @$pb.TagNumber(5)
  $core.int get targetScore => $_getIZ(4);
  @$pb.TagNumber(5)
  set targetScore($core.int v) {
    $_setUnsignedInt32(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasTargetScore() => $_has(4);
  @$pb.TagNumber(5)
  void clearTargetScore() => clearField(5);

  /// The seat that leads the current trick.
  @$pb.TagNumber(6)
  $core.int get leaderSeat => $_getIZ(5);
  @$pb.TagNumber(6)
  set leaderSeat($core.int v) {
    $_setUnsignedInt32(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasLeaderSeat() => $_has(5);
  @$pb.TagNumber(6)
  void clearLeaderSeat() => clearField(6);

  /// The seat whose turn it is.
  @$pb.TagNumber(7)
  $core.int get turnSeat => $_getIZ(6);
  @$pb.TagNumber(7)
  set turnSeat($core.int v) {
    $_setUnsignedInt32(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasTurnSeat() => $_has(6);
  @$pb.TagNumber(7)
  void clearTurnSeat() => clearField(7);

  /// The cards played to the current trick, in play order.
  @$pb.TagNumber(8)
  $core.List<HeartsTrickCard> get trick => $_getList(7);

  /// The trick number within the hand, starting at 1.
  @$pb.TagNumber(9)
  $core.int get trickNumber => $_getIZ(8);
  @$pb.TagNumber(9)
  set trickNumber($core.int v) {
    $_setUnsignedInt32(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasTrickNumber() => $_has(8);
  @$pb.TagNumber(9)
  void clearTrickNumber() => clearField(9);

  /// Whether hearts have been broken (a heart has been played).
  @$pb.TagNumber(10)
  $core.bool get heartsBroken => $_getBF(9);
  @$pb.TagNumber(10)
  set heartsBroken($core.bool v) {
    $_setBool(9, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasHeartsBroken() => $_has(9);
  @$pb.TagNumber(10)
  void clearHeartsBroken() => clearField(10);

  /// The viewer's own hand, sorted lowest first. Empty for the rail.
  @$pb.TagNumber(11)
  $core.List<$1.Card> get hand => $_getList(10);

  /// Per-card legality for the viewer's hand.
  @$pb.TagNumber(12)
  $core.List<HeartsCardLegality> get cardLegality => $_getList(11);

  /// Cards held per seat, in seat order. Counts only, never faces.
  @$pb.TagNumber(13)
  $core.List<$core.int> get handSizes => $_getList(12);

  /// Points taken so far this hand, per seat.
  @$pb.TagNumber(14)
  $core.List<$core.int> get takenPoints => $_getList(13);

  /// Cards taken so far this hand, per seat.
  @$pb.TagNumber(15)
  $core.List<$core.int> get takenCounts => $_getList(14);

  /// Whether each seat has submitted its pass, in seat order.
  @$pb.TagNumber(16)
  $core.List<$core.bool> get passed => $_getList(15);

  /// The hand scores once the hand completes, per seat.
  @$pb.TagNumber(17)
  $core.List<$core.int> get handScores => $_getList(16);

  /// Whether the match is over (someone reached the target score).
  @$pb.TagNumber(18)
  $core.bool get matchOver => $_getBF(17);
  @$pb.TagNumber(18)
  set matchOver($core.bool v) {
    $_setBool(17, v);
  }

  @$pb.TagNumber(18)
  $core.bool hasMatchOver() => $_has(17);
  @$pb.TagNumber(18)
  void clearMatchOver() => clearField(18);

  /// The winners once the match is over: every seat tied for the lowest.
  @$pb.TagNumber(19)
  $core.List<$core.int> get winners => $_getList(18);

  /// The moon shooter this hand, 0 when no one shot the moon.
  @$pb.TagNumber(20)
  $core.int get moonShooterSeat => $_getIZ(19);
  @$pb.TagNumber(20)
  set moonShooterSeat($core.int v) {
    $_setUnsignedInt32(19, v);
  }

  @$pb.TagNumber(20)
  $core.bool hasMoonShooterSeat() => $_has(19);
  @$pb.TagNumber(20)
  void clearMoonShooterSeat() => clearField(20);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
