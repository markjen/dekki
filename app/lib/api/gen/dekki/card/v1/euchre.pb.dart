//
//  Generated code. Do not modify.
//  source: dekki/card/v1/euchre.proto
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
import 'euchre.pbenum.dart';

export 'euchre.pbenum.dart';

/// Euchre rules for one game run (euchre v1). The fixed opposite teams
/// (seats 1 and 3 vs 2 and 4), 24-card deck, two trump rounds, dealer
/// pick-up and discard, bowers, going alone, and the scoring table are
/// pinned in docs/rules/euchre.md and modeled in spec/Euchre.tla.
class EuchreRules extends $pb.GeneratedMessage {
  factory EuchreRules({
    $core.int? targetScore,
    $core.bool? stickTheDealer,
    $core.bool? allowDefendAlone,
  }) {
    final $result = create();
    if (targetScore != null) {
      $result.targetScore = targetScore;
    }
    if (stickTheDealer != null) {
      $result.stickTheDealer = stickTheDealer;
    }
    if (allowDefendAlone != null) {
      $result.allowDefendAlone = allowDefendAlone;
    }
    return $result;
  }
  EuchreRules._() : super();
  factory EuchreRules.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EuchreRules.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreRules',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..a<$core.int>(1, _omitFieldNames ? '' : 'targetScore', $pb.PbFieldType.OU3)
    ..aOB(2, _omitFieldNames ? '' : 'stickTheDealer')
    ..aOB(3, _omitFieldNames ? '' : 'allowDefendAlone')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EuchreRules clone() => EuchreRules()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EuchreRules copyWith(void Function(EuchreRules) updates) =>
      super.copyWith((message) => updates(message as EuchreRules))
          as EuchreRules;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EuchreRules create() => EuchreRules._();
  EuchreRules createEmptyInstance() => create();
  static $pb.PbList<EuchreRules> createRepeated() => $pb.PbList<EuchreRules>();
  @$core.pragma('dart2js:noInline')
  static EuchreRules getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<EuchreRules>(create);
  static EuchreRules? _defaultInstance;

  /// Match target in team points; the first team to reach it wins the
  /// run. Default 10.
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

  /// When the second trump round passes out, the dealer must name trump.
  /// When false, the hand is thrown in and redealt instead. Official
  /// default (confirmed Dec 6, 2026, #42): true; the module implements
  /// both behaviours.
  @$pb.TagNumber(2)
  $core.bool get stickTheDealer => $_getBF(1);
  @$pb.TagNumber(2)
  set stickTheDealer($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasStickTheDealer() => $_has(1);
  @$pb.TagNumber(2)
  void clearStickTheDealer() => clearField(2);

  /// Whether a defender may defend alone against a lone maker. Official
  /// default (confirmed Dec 6, 2026, #42): false — only the maker may go
  /// alone. When true, each defender in turn, clockwise from the lone
  /// maker, may defend alone; the first to accept plays alone, their
  /// partner sits out too, and euchring the lone maker scores 4.
  @$pb.TagNumber(3)
  $core.bool get allowDefendAlone => $_getBF(2);
  @$pb.TagNumber(3)
  set allowDefendAlone($core.bool v) {
    $_setBool(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasAllowDefendAlone() => $_has(2);
  @$pb.TagNumber(3)
  void clearAllowDefendAlone() => clearField(3);
}

/// The suits a player may name as trump in the second trump round:
/// every suit except the upcard's suit.
class TrumpOptions extends $pb.GeneratedMessage {
  factory TrumpOptions({
    $core.Iterable<$1.Suit>? eligibleSuits,
    $core.bool? mayGoAlone,
  }) {
    final $result = create();
    if (eligibleSuits != null) {
      $result.eligibleSuits.addAll(eligibleSuits);
    }
    if (mayGoAlone != null) {
      $result.mayGoAlone = mayGoAlone;
    }
    return $result;
  }
  TrumpOptions._() : super();
  factory TrumpOptions.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory TrumpOptions.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'TrumpOptions',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<$1.Suit>(1, _omitFieldNames ? '' : 'eligibleSuits', $pb.PbFieldType.KE,
        valueOf: $1.Suit.valueOf,
        enumValues: $1.Suit.values,
        defaultEnumValue: $1.Suit.SUIT_UNSPECIFIED)
    ..aOB(2, _omitFieldNames ? '' : 'mayGoAlone')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  TrumpOptions clone() => TrumpOptions()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  TrumpOptions copyWith(void Function(TrumpOptions) updates) =>
      super.copyWith((message) => updates(message as TrumpOptions))
          as TrumpOptions;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static TrumpOptions create() => TrumpOptions._();
  TrumpOptions createEmptyInstance() => create();
  static $pb.PbList<TrumpOptions> createRepeated() =>
      $pb.PbList<TrumpOptions>();
  @$core.pragma('dart2js:noInline')
  static TrumpOptions getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<TrumpOptions>(create);
  static TrumpOptions? _defaultInstance;

  /// The suits the player may name as trump.
  @$pb.TagNumber(1)
  $core.List<$1.Suit> get eligibleSuits => $_getList(0);

  /// The maker may go alone once trump is named.
  @$pb.TagNumber(2)
  $core.bool get mayGoAlone => $_getBF(1);
  @$pb.TagNumber(2)
  set mayGoAlone($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasMayGoAlone() => $_has(1);
  @$pb.TagNumber(2)
  void clearMayGoAlone() => clearField(2);
}

/// Name a trump suit in the second trump round.
class TrumpChoice extends $pb.GeneratedMessage {
  factory TrumpChoice({
    $1.Suit? suit,
  }) {
    final $result = create();
    if (suit != null) {
      $result.suit = suit;
    }
    return $result;
  }
  TrumpChoice._() : super();
  factory TrumpChoice.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory TrumpChoice.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'TrumpChoice',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<$1.Suit>(1, _omitFieldNames ? '' : 'suit', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Suit.SUIT_UNSPECIFIED,
        valueOf: $1.Suit.valueOf,
        enumValues: $1.Suit.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  TrumpChoice clone() => TrumpChoice()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  TrumpChoice copyWith(void Function(TrumpChoice) updates) =>
      super.copyWith((message) => updates(message as TrumpChoice))
          as TrumpChoice;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static TrumpChoice create() => TrumpChoice._();
  TrumpChoice createEmptyInstance() => create();
  static $pb.PbList<TrumpChoice> createRepeated() => $pb.PbList<TrumpChoice>();
  @$core.pragma('dart2js:noInline')
  static TrumpChoice getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<TrumpChoice>(create);
  static TrumpChoice? _defaultInstance;

  /// The suit named as trump.
  @$pb.TagNumber(1)
  $1.Suit get suit => $_getN(0);
  @$pb.TagNumber(1)
  set suit($1.Suit v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSuit() => $_has(0);
  @$pb.TagNumber(1)
  void clearSuit() => clearField(1);
}

enum EuchreCommand_Action {
  orderUp,
  pass,
  discard,
  playCard,
  nameTrump,
  goAlone,
  notSet
}

/// One Euchre turn action. Exactly one variant is set.
class EuchreCommand extends $pb.GeneratedMessage {
  factory EuchreCommand({
    $1.Empty? orderUp,
    $1.Empty? pass,
    $1.Card? discard,
    $1.Card? playCard,
    TrumpChoice? nameTrump,
    $1.Empty? goAlone,
  }) {
    final $result = create();
    if (orderUp != null) {
      $result.orderUp = orderUp;
    }
    if (pass != null) {
      $result.pass = pass;
    }
    if (discard != null) {
      $result.discard = discard;
    }
    if (playCard != null) {
      $result.playCard = playCard;
    }
    if (nameTrump != null) {
      $result.nameTrump = nameTrump;
    }
    if (goAlone != null) {
      $result.goAlone = goAlone;
    }
    return $result;
  }
  EuchreCommand._() : super();
  factory EuchreCommand.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EuchreCommand.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, EuchreCommand_Action>
      _EuchreCommand_ActionByTag = {
    1: EuchreCommand_Action.orderUp,
    2: EuchreCommand_Action.pass,
    3: EuchreCommand_Action.discard,
    4: EuchreCommand_Action.playCard,
    5: EuchreCommand_Action.nameTrump,
    6: EuchreCommand_Action.goAlone,
    0: EuchreCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4, 5, 6])
    ..aOM<$1.Empty>(1, _omitFieldNames ? '' : 'orderUp',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Empty>(2, _omitFieldNames ? '' : 'pass',
        subBuilder: $1.Empty.create)
    ..aOM<$1.Card>(3, _omitFieldNames ? '' : 'discard',
        subBuilder: $1.Card.create)
    ..aOM<$1.Card>(4, _omitFieldNames ? '' : 'playCard',
        subBuilder: $1.Card.create)
    ..aOM<TrumpChoice>(5, _omitFieldNames ? '' : 'nameTrump',
        subBuilder: TrumpChoice.create)
    ..aOM<$1.Empty>(6, _omitFieldNames ? '' : 'goAlone',
        subBuilder: $1.Empty.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EuchreCommand clone() => EuchreCommand()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EuchreCommand copyWith(void Function(EuchreCommand) updates) =>
      super.copyWith((message) => updates(message as EuchreCommand))
          as EuchreCommand;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EuchreCommand create() => EuchreCommand._();
  EuchreCommand createEmptyInstance() => create();
  static $pb.PbList<EuchreCommand> createRepeated() =>
      $pb.PbList<EuchreCommand>();
  @$core.pragma('dart2js:noInline')
  static EuchreCommand getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<EuchreCommand>(create);
  static EuchreCommand? _defaultInstance;

  EuchreCommand_Action whichAction() =>
      _EuchreCommand_ActionByTag[$_whichOneof(0)]!;
  void clearAction() => clearField($_whichOneof(0));

  /// Round 1: accept the upcard's suit as trump. The dealer then
  /// picks up the upcard and discards.
  @$pb.TagNumber(1)
  $1.Empty get orderUp => $_getN(0);
  @$pb.TagNumber(1)
  set orderUp($1.Empty v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasOrderUp() => $_has(0);
  @$pb.TagNumber(1)
  void clearOrderUp() => clearField(1);
  @$pb.TagNumber(1)
  $1.Empty ensureOrderUp() => $_ensure(0);

  /// Pass in either trump round, or decline to go (or defend) alone.
  @$pb.TagNumber(2)
  $1.Empty get pass => $_getN(1);
  @$pb.TagNumber(2)
  set pass($1.Empty v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPass() => $_has(1);
  @$pb.TagNumber(2)
  void clearPass() => clearField(2);
  @$pb.TagNumber(2)
  $1.Empty ensurePass() => $_ensure(1);

  /// Dealer only: discard one card after picking up the upcard.
  @$pb.TagNumber(3)
  $1.Card get discard => $_getN(2);
  @$pb.TagNumber(3)
  set discard($1.Card v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasDiscard() => $_has(2);
  @$pb.TagNumber(3)
  void clearDiscard() => clearField(3);
  @$pb.TagNumber(3)
  $1.Card ensureDiscard() => $_ensure(2);

  /// Play a card to the current trick.
  @$pb.TagNumber(4)
  $1.Card get playCard => $_getN(3);
  @$pb.TagNumber(4)
  set playCard($1.Card v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPlayCard() => $_has(3);
  @$pb.TagNumber(4)
  void clearPlayCard() => clearField(4);
  @$pb.TagNumber(4)
  $1.Card ensurePlayCard() => $_ensure(3);

  /// Round 2: name a suit other than the upcard's suit as trump.
  @$pb.TagNumber(5)
  TrumpChoice get nameTrump => $_getN(4);
  @$pb.TagNumber(5)
  set nameTrump(TrumpChoice v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasNameTrump() => $_has(4);
  @$pb.TagNumber(5)
  void clearNameTrump() => clearField(5);
  @$pb.TagNumber(5)
  TrumpChoice ensureNameTrump() => $_ensure(4);

  /// The maker, before the first lead: play this hand without your
  /// partner. The partner sits out. In the declare-defend-alone phase,
  /// a defender: defend alone against the lone maker; your partner
  /// sits out too.
  @$pb.TagNumber(6)
  $1.Empty get goAlone => $_getN(5);
  @$pb.TagNumber(6)
  set goAlone($1.Empty v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasGoAlone() => $_has(5);
  @$pb.TagNumber(6)
  void clearGoAlone() => clearField(6);
  @$pb.TagNumber(6)
  $1.Empty ensureGoAlone() => $_ensure(5);
}

/// One card in the viewer's hand, with the flags the UI needs to show
/// the bowers: the left bower is the jack of the suit of the same
/// colour as trump, and it counts as trump.
class EuchreHandCard extends $pb.GeneratedMessage {
  factory EuchreHandCard({
    $1.Card? card,
    $core.bool? isLeftBower,
    $core.bool? countsAsTrump,
  }) {
    final $result = create();
    if (card != null) {
      $result.card = card;
    }
    if (isLeftBower != null) {
      $result.isLeftBower = isLeftBower;
    }
    if (countsAsTrump != null) {
      $result.countsAsTrump = countsAsTrump;
    }
    return $result;
  }
  EuchreHandCard._() : super();
  factory EuchreHandCard.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EuchreHandCard.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreHandCard',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<$1.Card>(1, _omitFieldNames ? '' : 'card', subBuilder: $1.Card.create)
    ..aOB(2, _omitFieldNames ? '' : 'isLeftBower')
    ..aOB(3, _omitFieldNames ? '' : 'countsAsTrump')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EuchreHandCard clone() => EuchreHandCard()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EuchreHandCard copyWith(void Function(EuchreHandCard) updates) =>
      super.copyWith((message) => updates(message as EuchreHandCard))
          as EuchreHandCard;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EuchreHandCard create() => EuchreHandCard._();
  EuchreHandCard createEmptyInstance() => create();
  static $pb.PbList<EuchreHandCard> createRepeated() =>
      $pb.PbList<EuchreHandCard>();
  @$core.pragma('dart2js:noInline')
  static EuchreHandCard getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<EuchreHandCard>(create);
  static EuchreHandCard? _defaultInstance;

  /// The card itself.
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

  /// The jack of the suit of the same colour as trump.
  @$pb.TagNumber(2)
  $core.bool get isLeftBower => $_getBF(1);
  @$pb.TagNumber(2)
  set isLeftBower($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasIsLeftBower() => $_has(1);
  @$pb.TagNumber(2)
  void clearIsLeftBower() => clearField(2);

  /// The card's effective suit is trump (either bower, or a card of the
  /// trump suit).
  @$pb.TagNumber(3)
  $core.bool get countsAsTrump => $_getBF(2);
  @$pb.TagNumber(3)
  set countsAsTrump($core.bool v) {
    $_setBool(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasCountsAsTrump() => $_has(2);
  @$pb.TagNumber(3)
  void clearCountsAsTrump() => clearField(3);
}

/// A legal move for the viewing seat, with the explanation the UI
/// shows for it.
class EuchreLegalMove extends $pb.GeneratedMessage {
  factory EuchreLegalMove({
    EuchreCommand? command,
    $core.String? explanation,
  }) {
    final $result = create();
    if (command != null) {
      $result.command = command;
    }
    if (explanation != null) {
      $result.explanation = explanation;
    }
    return $result;
  }
  EuchreLegalMove._() : super();
  factory EuchreLegalMove.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EuchreLegalMove.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreLegalMove',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<EuchreCommand>(1, _omitFieldNames ? '' : 'command',
        subBuilder: EuchreCommand.create)
    ..aOS(2, _omitFieldNames ? '' : 'explanation')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EuchreLegalMove clone() => EuchreLegalMove()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EuchreLegalMove copyWith(void Function(EuchreLegalMove) updates) =>
      super.copyWith((message) => updates(message as EuchreLegalMove))
          as EuchreLegalMove;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EuchreLegalMove create() => EuchreLegalMove._();
  EuchreLegalMove createEmptyInstance() => create();
  static $pb.PbList<EuchreLegalMove> createRepeated() =>
      $pb.PbList<EuchreLegalMove>();
  @$core.pragma('dart2js:noInline')
  static EuchreLegalMove getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<EuchreLegalMove>(create);
  static EuchreLegalMove? _defaultInstance;

  /// The command that performs the move.
  @$pb.TagNumber(1)
  EuchreCommand get command => $_getN(0);
  @$pb.TagNumber(1)
  set command(EuchreCommand v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCommand() => $_has(0);
  @$pb.TagNumber(1)
  void clearCommand() => clearField(1);
  @$pb.TagNumber(1)
  EuchreCommand ensureCommand() => $_ensure(0);

  /// Why this move is legal, in UI copy.
  @$pb.TagNumber(2)
  $core.String get explanation => $_getSZ(1);
  @$pb.TagNumber(2)
  set explanation($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasExplanation() => $_has(1);
  @$pb.TagNumber(2)
  void clearExplanation() => clearField(2);
}

/// The Euchre view for one seat: its own hand (with bower flags), the
/// public state, and its legal moves. The kitty stays hidden; the
/// upcard shows while it is still on the table.
class EuchreView extends $pb.GeneratedMessage {
  factory EuchreView({
    EuchrePhase? phase,
    $1.Suit? trump,
    $1.Card? upcard,
    $core.int? dealerSeat,
    $core.int? turnSeat,
    $core.int? makerSeat,
    $core.int? aloneSeat,
    $core.Iterable<EuchreHandCard>? hand,
    $core.Iterable<$1.Card>? currentTrick,
    $core.Iterable<$core.int>? teamTricks,
    $core.Iterable<$core.int>? handPoints,
    $core.int? targetScore,
    $core.Iterable<EuchreLegalMove>? legalMoves,
    $core.bool? thrownIn,
    $core.int? defendAloneSeat,
  }) {
    final $result = create();
    if (phase != null) {
      $result.phase = phase;
    }
    if (trump != null) {
      $result.trump = trump;
    }
    if (upcard != null) {
      $result.upcard = upcard;
    }
    if (dealerSeat != null) {
      $result.dealerSeat = dealerSeat;
    }
    if (turnSeat != null) {
      $result.turnSeat = turnSeat;
    }
    if (makerSeat != null) {
      $result.makerSeat = makerSeat;
    }
    if (aloneSeat != null) {
      $result.aloneSeat = aloneSeat;
    }
    if (hand != null) {
      $result.hand.addAll(hand);
    }
    if (currentTrick != null) {
      $result.currentTrick.addAll(currentTrick);
    }
    if (teamTricks != null) {
      $result.teamTricks.addAll(teamTricks);
    }
    if (handPoints != null) {
      $result.handPoints.addAll(handPoints);
    }
    if (targetScore != null) {
      $result.targetScore = targetScore;
    }
    if (legalMoves != null) {
      $result.legalMoves.addAll(legalMoves);
    }
    if (thrownIn != null) {
      $result.thrownIn = thrownIn;
    }
    if (defendAloneSeat != null) {
      $result.defendAloneSeat = defendAloneSeat;
    }
    return $result;
  }
  EuchreView._() : super();
  factory EuchreView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EuchreView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<EuchrePhase>(1, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: EuchrePhase.EUCHRE_PHASE_UNSPECIFIED,
        valueOf: EuchrePhase.valueOf,
        enumValues: EuchrePhase.values)
    ..e<$1.Suit>(2, _omitFieldNames ? '' : 'trump', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Suit.SUIT_UNSPECIFIED,
        valueOf: $1.Suit.valueOf,
        enumValues: $1.Suit.values)
    ..aOM<$1.Card>(3, _omitFieldNames ? '' : 'upcard',
        subBuilder: $1.Card.create)
    ..a<$core.int>(4, _omitFieldNames ? '' : 'dealerSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(5, _omitFieldNames ? '' : 'turnSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(6, _omitFieldNames ? '' : 'makerSeat', $pb.PbFieldType.OU3)
    ..a<$core.int>(7, _omitFieldNames ? '' : 'aloneSeat', $pb.PbFieldType.OU3)
    ..pc<EuchreHandCard>(8, _omitFieldNames ? '' : 'hand', $pb.PbFieldType.PM,
        subBuilder: EuchreHandCard.create)
    ..pc<$1.Card>(9, _omitFieldNames ? '' : 'currentTrick', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..p<$core.int>(10, _omitFieldNames ? '' : 'teamTricks', $pb.PbFieldType.KU3)
    ..p<$core.int>(11, _omitFieldNames ? '' : 'handPoints', $pb.PbFieldType.KU3)
    ..a<$core.int>(
        12, _omitFieldNames ? '' : 'targetScore', $pb.PbFieldType.OU3)
    ..pc<EuchreLegalMove>(
        13, _omitFieldNames ? '' : 'legalMoves', $pb.PbFieldType.PM,
        subBuilder: EuchreLegalMove.create)
    ..aOB(14, _omitFieldNames ? '' : 'thrownIn')
    ..a<$core.int>(
        15, _omitFieldNames ? '' : 'defendAloneSeat', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EuchreView clone() => EuchreView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EuchreView copyWith(void Function(EuchreView) updates) =>
      super.copyWith((message) => updates(message as EuchreView)) as EuchreView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EuchreView create() => EuchreView._();
  EuchreView createEmptyInstance() => create();
  static $pb.PbList<EuchreView> createRepeated() => $pb.PbList<EuchreView>();
  @$core.pragma('dart2js:noInline')
  static EuchreView getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<EuchreView>(create);
  static EuchreView? _defaultInstance;

  /// The hand's phase.
  @$pb.TagNumber(1)
  EuchrePhase get phase => $_getN(0);
  @$pb.TagNumber(1)
  set phase(EuchrePhase v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPhase() => $_has(0);
  @$pb.TagNumber(1)
  void clearPhase() => clearField(1);

  /// Trump once named; SUIT_UNSPECIFIED while bidding.
  @$pb.TagNumber(2)
  $1.Suit get trump => $_getN(1);
  @$pb.TagNumber(2)
  set trump($1.Suit v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasTrump() => $_has(1);
  @$pb.TagNumber(2)
  void clearTrump() => clearField(2);

  /// The turned-up card, while it is still on the table.
  @$pb.TagNumber(3)
  $1.Card get upcard => $_getN(2);
  @$pb.TagNumber(3)
  set upcard($1.Card v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasUpcard() => $_has(2);
  @$pb.TagNumber(3)
  void clearUpcard() => clearField(3);
  @$pb.TagNumber(3)
  $1.Card ensureUpcard() => $_ensure(2);

  /// Seats are 1-based; 0 means no seat (maker/alone while bidding).
  @$pb.TagNumber(4)
  $core.int get dealerSeat => $_getIZ(3);
  @$pb.TagNumber(4)
  set dealerSeat($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasDealerSeat() => $_has(3);
  @$pb.TagNumber(4)
  void clearDealerSeat() => clearField(4);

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

  /// The seat that made trump; 0 while bidding.
  @$pb.TagNumber(6)
  $core.int get makerSeat => $_getIZ(5);
  @$pb.TagNumber(6)
  set makerSeat($core.int v) {
    $_setUnsignedInt32(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasMakerSeat() => $_has(5);
  @$pb.TagNumber(6)
  void clearMakerSeat() => clearField(6);

  /// The seat playing alone, if any; 0 when no one is alone.
  @$pb.TagNumber(7)
  $core.int get aloneSeat => $_getIZ(6);
  @$pb.TagNumber(7)
  set aloneSeat($core.int v) {
    $_setUnsignedInt32(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasAloneSeat() => $_has(6);
  @$pb.TagNumber(7)
  void clearAloneSeat() => clearField(7);

  /// The viewer's own hand, with bower flags.
  @$pb.TagNumber(8)
  $core.List<EuchreHandCard> get hand => $_getList(7);

  /// Cards played to the current trick, in play order.
  @$pb.TagNumber(9)
  $core.List<$1.Card> get currentTrick => $_getList(8);

  /// Tricks won by each team this hand: index 0 is seats 1 and 3.
  @$pb.TagNumber(10)
  $core.List<$core.int> get teamTricks => $_getList(9);

  /// Team points from this hand once complete; empty while playing.
  @$pb.TagNumber(11)
  $core.List<$core.int> get handPoints => $_getList(10);

  /// The match target from EuchreRules.
  @$pb.TagNumber(12)
  $core.int get targetScore => $_getIZ(11);
  @$pb.TagNumber(12)
  set targetScore($core.int v) {
    $_setUnsignedInt32(11, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasTargetScore() => $_has(11);
  @$pb.TagNumber(12)
  void clearTargetScore() => clearField(12);

  /// Legal moves for the viewing seat, with explanations.
  @$pb.TagNumber(13)
  $core.List<EuchreLegalMove> get legalMoves => $_getList(12);

  /// True when the hand was thrown in (second round passed out, redeal).
  @$pb.TagNumber(14)
  $core.bool get thrownIn => $_getBF(13);
  @$pb.TagNumber(14)
  set thrownIn($core.bool v) {
    $_setBool(13, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasThrownIn() => $_has(13);
  @$pb.TagNumber(14)
  void clearThrownIn() => clearField(14);

  /// The defender playing alone against the lone maker, if any; 0 when
  /// no defender is alone. Their partner sits out too.
  @$pb.TagNumber(15)
  $core.int get defendAloneSeat => $_getIZ(14);
  @$pb.TagNumber(15)
  set defendAloneSeat($core.int v) {
    $_setUnsignedInt32(14, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasDefendAloneSeat() => $_has(14);
  @$pb.TagNumber(15)
  void clearDefendAloneSeat() => clearField(15);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
