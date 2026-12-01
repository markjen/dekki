//
//  Generated code. Do not modify.
//  source: dekki/card/v1/common.proto
//
// @dart = 2.12

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_final_fields
// ignore_for_file: unnecessary_import, unnecessary_this, unused_import

import 'dart:core' as $core;

import 'package:fixnum/fixnum.dart' as $fixnum;
import 'package:protobuf/protobuf.dart' as $pb;

import 'common.pbenum.dart';

export 'common.pbenum.dart';

/// One playing card, identified by rank and suit. A single-deck game has
/// no duplicate cards, so a card is its own identity.
class Card extends $pb.GeneratedMessage {
  factory Card({
    Rank? rank,
    Suit? suit,
  }) {
    final $result = create();
    if (rank != null) {
      $result.rank = rank;
    }
    if (suit != null) {
      $result.suit = suit;
    }
    return $result;
  }
  Card._() : super();
  factory Card.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Card.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Card',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<Rank>(1, _omitFieldNames ? '' : 'rank', $pb.PbFieldType.OE,
        defaultOrMaker: Rank.RANK_UNSPECIFIED,
        valueOf: Rank.valueOf,
        enumValues: Rank.values)
    ..e<Suit>(2, _omitFieldNames ? '' : 'suit', $pb.PbFieldType.OE,
        defaultOrMaker: Suit.SUIT_UNSPECIFIED,
        valueOf: Suit.valueOf,
        enumValues: Suit.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Card clone() => Card()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Card copyWith(void Function(Card) updates) =>
      super.copyWith((message) => updates(message as Card)) as Card;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Card create() => Card._();
  Card createEmptyInstance() => create();
  static $pb.PbList<Card> createRepeated() => $pb.PbList<Card>();
  @$core.pragma('dart2js:noInline')
  static Card getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Card>(create);
  static Card? _defaultInstance;

  /// The card's rank.
  @$pb.TagNumber(1)
  Rank get rank => $_getN(0);
  @$pb.TagNumber(1)
  set rank(Rank v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRank() => $_has(0);
  @$pb.TagNumber(1)
  void clearRank() => clearField(1);

  /// The card's suit.
  @$pb.TagNumber(2)
  Suit get suit => $_getN(1);
  @$pb.TagNumber(2)
  set suit(Suit v) {
    setField(2, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSuit() => $_has(1);
  @$pb.TagNumber(2)
  void clearSuit() => clearField(2);
}

/// An ordered list of cards, as played, passed or dealt together.
class CardList extends $pb.GeneratedMessage {
  factory CardList({
    $core.Iterable<Card>? cards,
  }) {
    final $result = create();
    if (cards != null) {
      $result.cards.addAll(cards);
    }
    return $result;
  }
  CardList._() : super();
  factory CardList.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CardList.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CardList',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<Card>(1, _omitFieldNames ? '' : 'cards', $pb.PbFieldType.PM,
        subBuilder: Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CardList clone() => CardList()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CardList copyWith(void Function(CardList) updates) =>
      super.copyWith((message) => updates(message as CardList)) as CardList;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CardList create() => CardList._();
  CardList createEmptyInstance() => create();
  static $pb.PbList<CardList> createRepeated() => $pb.PbList<CardList>();
  @$core.pragma('dart2js:noInline')
  static CardList getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<CardList>(create);
  static CardList? _defaultInstance;

  /// The cards, in play order.
  @$pb.TagNumber(1)
  $core.List<Card> get cards => $_getList(0);
}

/// The empty message, used for commands and actions that carry no payload
/// (for example starting a hand or passing a turn).
class Empty extends $pb.GeneratedMessage {
  factory Empty() => create();
  Empty._() : super();
  factory Empty.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory Empty.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'Empty',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  Empty clone() => Empty()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  Empty copyWith(void Function(Empty) updates) =>
      super.copyWith((message) => updates(message as Empty)) as Empty;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static Empty create() => Empty._();
  Empty createEmptyInstance() => create();
  static $pb.PbList<Empty> createRepeated() => $pb.PbList<Empty>();
  @$core.pragma('dart2js:noInline')
  static Empty getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<Empty>(create);
  static Empty? _defaultInstance;
}

/// A chip amount attributed to one member.
class MemberAmount extends $pb.GeneratedMessage {
  factory MemberAmount({
    $core.String? memberId,
    $fixnum.Int64? amount,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (amount != null) {
      $result.amount = amount;
    }
    return $result;
  }
  MemberAmount._() : super();
  factory MemberAmount.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory MemberAmount.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'MemberAmount',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..a<$fixnum.Int64>(2, _omitFieldNames ? '' : 'amount', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  MemberAmount clone() => MemberAmount()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  MemberAmount copyWith(void Function(MemberAmount) updates) =>
      super.copyWith((message) => updates(message as MemberAmount))
          as MemberAmount;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static MemberAmount create() => MemberAmount._();
  MemberAmount createEmptyInstance() => create();
  static $pb.PbList<MemberAmount> createRepeated() =>
      $pb.PbList<MemberAmount>();
  @$core.pragma('dart2js:noInline')
  static MemberAmount getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<MemberAmount>(create);
  static MemberAmount? _defaultInstance;

  /// The member the amount belongs to.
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

  /// The amount in chips.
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

/// A score shared by a group of members, for example a Euchre team.
class GameScore extends $pb.GeneratedMessage {
  factory GameScore({
    $core.Iterable<$core.String>? memberIds,
    $fixnum.Int64? points,
  }) {
    final $result = create();
    if (memberIds != null) {
      $result.memberIds.addAll(memberIds);
    }
    if (points != null) {
      $result.points = points;
    }
    return $result;
  }
  GameScore._() : super();
  factory GameScore.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GameScore.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GameScore',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pPS(1, _omitFieldNames ? '' : 'memberIds')
    ..a<$fixnum.Int64>(2, _omitFieldNames ? '' : 'points', $pb.PbFieldType.OS6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GameScore clone() => GameScore()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GameScore copyWith(void Function(GameScore) updates) =>
      super.copyWith((message) => updates(message as GameScore)) as GameScore;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GameScore create() => GameScore._();
  GameScore createEmptyInstance() => create();
  static $pb.PbList<GameScore> createRepeated() => $pb.PbList<GameScore>();
  @$core.pragma('dart2js:noInline')
  static GameScore getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<GameScore>(create);
  static GameScore? _defaultInstance;

  /// The members sharing this score, in seat order where applicable.
  @$pb.TagNumber(1)
  $core.List<$core.String> get memberIds => $_getList(0);

  /// The shared point total; may be negative.
  @$pb.TagNumber(2)
  $fixnum.Int64 get points => $_getI64(1);
  @$pb.TagNumber(2)
  set points($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPoints() => $_has(1);
  @$pb.TagNumber(2)
  void clearPoints() => clearField(2);
}

/// Cards one member played, as recorded in an event or a hand view.
class PlayedCards extends $pb.GeneratedMessage {
  factory PlayedCards({
    $core.String? memberId,
    $core.Iterable<Card>? cards,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (cards != null) {
      $result.cards.addAll(cards);
    }
    return $result;
  }
  PlayedCards._() : super();
  factory PlayedCards.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory PlayedCards.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'PlayedCards',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..pc<Card>(2, _omitFieldNames ? '' : 'cards', $pb.PbFieldType.PM,
        subBuilder: Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  PlayedCards clone() => PlayedCards()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  PlayedCards copyWith(void Function(PlayedCards) updates) =>
      super.copyWith((message) => updates(message as PlayedCards))
          as PlayedCards;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static PlayedCards create() => PlayedCards._();
  PlayedCards createEmptyInstance() => create();
  static $pb.PbList<PlayedCards> createRepeated() => $pb.PbList<PlayedCards>();
  @$core.pragma('dart2js:noInline')
  static PlayedCards getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<PlayedCards>(create);
  static PlayedCards? _defaultInstance;

  /// The member who played the cards.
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

  /// The cards played, in play order.
  @$pb.TagNumber(2)
  $core.List<Card> get cards => $_getList(1);
}

/// A card-selection action offered to a player: which cards may be chosen
/// and how many.
class CardSelection extends $pb.GeneratedMessage {
  factory CardSelection({
    $core.Iterable<Card>? eligibleCards,
    $core.int? minCards,
    $core.int? maxCards,
  }) {
    final $result = create();
    if (eligibleCards != null) {
      $result.eligibleCards.addAll(eligibleCards);
    }
    if (minCards != null) {
      $result.minCards = minCards;
    }
    if (maxCards != null) {
      $result.maxCards = maxCards;
    }
    return $result;
  }
  CardSelection._() : super();
  factory CardSelection.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CardSelection.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CardSelection',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<Card>(1, _omitFieldNames ? '' : 'eligibleCards', $pb.PbFieldType.PM,
        subBuilder: Card.create)
    ..a<$core.int>(2, _omitFieldNames ? '' : 'minCards', $pb.PbFieldType.OU3)
    ..a<$core.int>(3, _omitFieldNames ? '' : 'maxCards', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CardSelection clone() => CardSelection()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CardSelection copyWith(void Function(CardSelection) updates) =>
      super.copyWith((message) => updates(message as CardSelection))
          as CardSelection;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CardSelection create() => CardSelection._();
  CardSelection createEmptyInstance() => create();
  static $pb.PbList<CardSelection> createRepeated() =>
      $pb.PbList<CardSelection>();
  @$core.pragma('dart2js:noInline')
  static CardSelection getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CardSelection>(create);
  static CardSelection? _defaultInstance;

  /// The cards the player may choose from.
  @$pb.TagNumber(1)
  $core.List<Card> get eligibleCards => $_getList(0);

  /// The fewest cards the player must choose.
  @$pb.TagNumber(2)
  $core.int get minCards => $_getIZ(1);
  @$pb.TagNumber(2)
  set minCards($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasMinCards() => $_has(1);
  @$pb.TagNumber(2)
  void clearMinCards() => clearField(2);

  /// The most cards the player may choose.
  @$pb.TagNumber(3)
  $core.int get maxCards => $_getIZ(2);
  @$pb.TagNumber(3)
  set maxCards($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasMaxCards() => $_has(2);
  @$pb.TagNumber(3)
  void clearMaxCards() => clearField(3);
}

/// Structured domain error detail attached to gRPC and Connect error responses.
class ErrorInfo extends $pb.GeneratedMessage {
  factory ErrorInfo({
    ErrorReason? reason,
    $core.String? domain,
    $core.Map<$core.String, $core.String>? metadata,
  }) {
    final $result = create();
    if (reason != null) {
      $result.reason = reason;
    }
    if (domain != null) {
      $result.domain = domain;
    }
    if (metadata != null) {
      $result.metadata.addAll(metadata);
    }
    return $result;
  }
  ErrorInfo._() : super();
  factory ErrorInfo.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ErrorInfo.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ErrorInfo',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..e<ErrorReason>(1, _omitFieldNames ? '' : 'reason', $pb.PbFieldType.OE,
        defaultOrMaker: ErrorReason.ERROR_REASON_UNSPECIFIED,
        valueOf: ErrorReason.valueOf,
        enumValues: ErrorReason.values)
    ..aOS(2, _omitFieldNames ? '' : 'domain')
    ..m<$core.String, $core.String>(3, _omitFieldNames ? '' : 'metadata',
        entryClassName: 'ErrorInfo.MetadataEntry',
        keyFieldType: $pb.PbFieldType.OS,
        valueFieldType: $pb.PbFieldType.OS,
        packageName: const $pb.PackageName('dekki.card.v1'))
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ErrorInfo clone() => ErrorInfo()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ErrorInfo copyWith(void Function(ErrorInfo) updates) =>
      super.copyWith((message) => updates(message as ErrorInfo)) as ErrorInfo;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ErrorInfo create() => ErrorInfo._();
  ErrorInfo createEmptyInstance() => create();
  static $pb.PbList<ErrorInfo> createRepeated() => $pb.PbList<ErrorInfo>();
  @$core.pragma('dart2js:noInline')
  static ErrorInfo getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<ErrorInfo>(create);
  static ErrorInfo? _defaultInstance;

  /// The machine-readable reason for the failure.
  @$pb.TagNumber(1)
  ErrorReason get reason => $_getN(0);
  @$pb.TagNumber(1)
  set reason(ErrorReason v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasReason() => $_has(0);
  @$pb.TagNumber(1)
  void clearReason() => clearField(1);

  /// The error domain; always `dekki.card.v1` for this service.
  @$pb.TagNumber(2)
  $core.String get domain => $_getSZ(1);
  @$pb.TagNumber(2)
  set domain($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasDomain() => $_has(1);
  @$pb.TagNumber(2)
  void clearDomain() => clearField(2);

  /// Extra detail, always including `method` (the RPC name). Stale-version
  /// errors add `current_version`; name errors add `name_kind` and
  /// `name_reason`. See docs/api/errors.md.
  @$pb.TagNumber(3)
  $core.Map<$core.String, $core.String> get metadata => $_getMap(2);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
