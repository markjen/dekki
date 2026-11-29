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

import 'common.pb.dart' as $0;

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

class HeartsCommand extends $pb.GeneratedMessage {
  factory HeartsCommand({
    $0.CardList? passCards,
    $0.Card? playCard,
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
    ..aOM<$0.CardList>(1, _omitFieldNames ? '' : 'passCards',
        subBuilder: $0.CardList.create)
    ..aOM<$0.Card>(2, _omitFieldNames ? '' : 'playCard',
        subBuilder: $0.Card.create)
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

  @$pb.TagNumber(1)
  $0.CardList get passCards => $_getN(0);
  @$pb.TagNumber(1)
  set passCards($0.CardList v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPassCards() => $_has(0);
  @$pb.TagNumber(1)
  void clearPassCards() => clearField(1);
  @$pb.TagNumber(1)
  $0.CardList ensurePassCards() => $_ensure(0);

  @$pb.TagNumber(2)
  $0.Card get playCard => $_getN(1);
  @$pb.TagNumber(2)
  set playCard($0.Card v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPlayCard() => $_has(1);
  @$pb.TagNumber(2)
  void clearPlayCard() => clearField(2);
  @$pb.TagNumber(2)
  $0.Card ensurePlayCard() => $_ensure(1);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
