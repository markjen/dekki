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

import 'common.pb.dart' as $1;

class BigTwoRules extends $pb.GeneratedMessage {
  factory BigTwoRules() => create();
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
}

enum BigTwoCommand_Action { playCards, passTurn, notSet }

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

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
