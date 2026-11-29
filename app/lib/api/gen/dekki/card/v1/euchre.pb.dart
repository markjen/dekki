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

import 'common.pb.dart' as $0;
import 'common.pbenum.dart' as $0;

class EuchreRules extends $pb.GeneratedMessage {
  factory EuchreRules({
    $core.int? targetScore,
  }) {
    final $result = create();
    if (targetScore != null) {
      $result.targetScore = targetScore;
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

class TrumpOptions extends $pb.GeneratedMessage {
  factory TrumpOptions({
    $core.Iterable<$0.Suit>? eligibleSuits,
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
    ..pc<$0.Suit>(1, _omitFieldNames ? '' : 'eligibleSuits', $pb.PbFieldType.KE,
        valueOf: $0.Suit.valueOf,
        enumValues: $0.Suit.values,
        defaultEnumValue: $0.Suit.SUIT_UNSPECIFIED)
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

  @$pb.TagNumber(1)
  $core.List<$0.Suit> get eligibleSuits => $_getList(0);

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

class TrumpChoice extends $pb.GeneratedMessage {
  factory TrumpChoice({
    $0.Suit? suit,
    $core.bool? goAlone,
  }) {
    final $result = create();
    if (suit != null) {
      $result.suit = suit;
    }
    if (goAlone != null) {
      $result.goAlone = goAlone;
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
    ..e<$0.Suit>(1, _omitFieldNames ? '' : 'suit', $pb.PbFieldType.OE,
        defaultOrMaker: $0.Suit.SUIT_UNSPECIFIED,
        valueOf: $0.Suit.valueOf,
        enumValues: $0.Suit.values)
    ..aOB(2, _omitFieldNames ? '' : 'goAlone')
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

  @$pb.TagNumber(1)
  $0.Suit get suit => $_getN(0);
  @$pb.TagNumber(1)
  set suit($0.Suit v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSuit() => $_has(0);
  @$pb.TagNumber(1)
  void clearSuit() => clearField(1);

  @$pb.TagNumber(2)
  $core.bool get goAlone => $_getBF(1);
  @$pb.TagNumber(2)
  set goAlone($core.bool v) {
    $_setBool(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasGoAlone() => $_has(1);
  @$pb.TagNumber(2)
  void clearGoAlone() => clearField(2);
}

enum EuchreCommand_Action { chooseTrump, passTurn, discard, playCard, notSet }

class EuchreCommand extends $pb.GeneratedMessage {
  factory EuchreCommand({
    TrumpChoice? chooseTrump,
    $0.Empty? passTurn,
    $0.Card? discard,
    $0.Card? playCard,
  }) {
    final $result = create();
    if (chooseTrump != null) {
      $result.chooseTrump = chooseTrump;
    }
    if (passTurn != null) {
      $result.passTurn = passTurn;
    }
    if (discard != null) {
      $result.discard = discard;
    }
    if (playCard != null) {
      $result.playCard = playCard;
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
    1: EuchreCommand_Action.chooseTrump,
    2: EuchreCommand_Action.passTurn,
    3: EuchreCommand_Action.discard,
    4: EuchreCommand_Action.playCard,
    0: EuchreCommand_Action.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EuchreCommand',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [1, 2, 3, 4])
    ..aOM<TrumpChoice>(1, _omitFieldNames ? '' : 'chooseTrump',
        subBuilder: TrumpChoice.create)
    ..aOM<$0.Empty>(2, _omitFieldNames ? '' : 'passTurn',
        subBuilder: $0.Empty.create)
    ..aOM<$0.Card>(3, _omitFieldNames ? '' : 'discard',
        subBuilder: $0.Card.create)
    ..aOM<$0.Card>(4, _omitFieldNames ? '' : 'playCard',
        subBuilder: $0.Card.create)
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

  @$pb.TagNumber(1)
  TrumpChoice get chooseTrump => $_getN(0);
  @$pb.TagNumber(1)
  set chooseTrump(TrumpChoice v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasChooseTrump() => $_has(0);
  @$pb.TagNumber(1)
  void clearChooseTrump() => clearField(1);
  @$pb.TagNumber(1)
  TrumpChoice ensureChooseTrump() => $_ensure(0);

  @$pb.TagNumber(2)
  $0.Empty get passTurn => $_getN(1);
  @$pb.TagNumber(2)
  set passTurn($0.Empty v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPassTurn() => $_has(1);
  @$pb.TagNumber(2)
  void clearPassTurn() => clearField(2);
  @$pb.TagNumber(2)
  $0.Empty ensurePassTurn() => $_ensure(1);

  @$pb.TagNumber(3)
  $0.Card get discard => $_getN(2);
  @$pb.TagNumber(3)
  set discard($0.Card v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasDiscard() => $_has(2);
  @$pb.TagNumber(3)
  void clearDiscard() => clearField(3);
  @$pb.TagNumber(3)
  $0.Card ensureDiscard() => $_ensure(2);

  @$pb.TagNumber(4)
  $0.Card get playCard => $_getN(3);
  @$pb.TagNumber(4)
  set playCard($0.Card v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPlayCard() => $_has(3);
  @$pb.TagNumber(4)
  void clearPlayCard() => clearField(4);
  @$pb.TagNumber(4)
  $0.Card ensurePlayCard() => $_ensure(3);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
