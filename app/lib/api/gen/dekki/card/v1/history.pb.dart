//
//  Generated code. Do not modify.
//  source: dekki/card/v1/history.proto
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
import 'common.pbenum.dart' as $1;
import 'history.pbenum.dart';
import 'holdem.pb.dart' as $2;
import 'table.pb.dart' as $6;

export 'history.pbenum.dart';

/// Request to read a page of a session's event log.
class ReadEventsRequest extends $pb.GeneratedMessage {
  factory ReadEventsRequest({
    $core.String? sessionId,
    $fixnum.Int64? afterCursor,
    $core.int? limit,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (afterCursor != null) {
      $result.afterCursor = afterCursor;
    }
    if (limit != null) {
      $result.limit = limit;
    }
    return $result;
  }
  ReadEventsRequest._() : super();
  factory ReadEventsRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ReadEventsRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ReadEventsRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'afterCursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$core.int>(3, _omitFieldNames ? '' : 'limit', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ReadEventsRequest clone() => ReadEventsRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ReadEventsRequest copyWith(void Function(ReadEventsRequest) updates) =>
      super.copyWith((message) => updates(message as ReadEventsRequest))
          as ReadEventsRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ReadEventsRequest create() => ReadEventsRequest._();
  ReadEventsRequest createEmptyInstance() => create();
  static $pb.PbList<ReadEventsRequest> createRepeated() =>
      $pb.PbList<ReadEventsRequest>();
  @$core.pragma('dart2js:noInline')
  static ReadEventsRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ReadEventsRequest>(create);
  static ReadEventsRequest? _defaultInstance;

  /// The session whose events to read.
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

  /// Return events after this cursor; 0 reads from the start.
  @$pb.TagNumber(2)
  $fixnum.Int64 get afterCursor => $_getI64(1);
  @$pb.TagNumber(2)
  set afterCursor($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasAfterCursor() => $_has(1);
  @$pb.TagNumber(2)
  void clearAfterCursor() => clearField(2);

  /// Default 100, maximum 500; larger values are clamped by the server.
  @$pb.TagNumber(3)
  $core.int get limit => $_getIZ(2);
  @$pb.TagNumber(3)
  set limit($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasLimit() => $_has(2);
  @$pb.TagNumber(3)
  void clearLimit() => clearField(3);
}

/// Response to reading events: the page, the next cursor, and, when the
/// page reaches the head, the current view.
class ReadEventsResponse extends $pb.GeneratedMessage {
  factory ReadEventsResponse({
    $core.Iterable<EventView>? events,
    $fixnum.Int64? nextCursor,
    $core.bool? hasMore,
    $6.SessionView? resetSnapshot,
    $6.SessionView? headView,
  }) {
    final $result = create();
    if (events != null) {
      $result.events.addAll(events);
    }
    if (nextCursor != null) {
      $result.nextCursor = nextCursor;
    }
    if (hasMore != null) {
      $result.hasMore = hasMore;
    }
    if (resetSnapshot != null) {
      $result.resetSnapshot = resetSnapshot;
    }
    if (headView != null) {
      $result.headView = headView;
    }
    return $result;
  }
  ReadEventsResponse._() : super();
  factory ReadEventsResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ReadEventsResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ReadEventsResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<EventView>(1, _omitFieldNames ? '' : 'events', $pb.PbFieldType.PM,
        subBuilder: EventView.create)
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'nextCursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOB(3, _omitFieldNames ? '' : 'hasMore')
    ..aOM<$6.SessionView>(4, _omitFieldNames ? '' : 'resetSnapshot',
        subBuilder: $6.SessionView.create)
    ..aOM<$6.SessionView>(5, _omitFieldNames ? '' : 'headView',
        subBuilder: $6.SessionView.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ReadEventsResponse clone() => ReadEventsResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ReadEventsResponse copyWith(void Function(ReadEventsResponse) updates) =>
      super.copyWith((message) => updates(message as ReadEventsResponse))
          as ReadEventsResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ReadEventsResponse create() => ReadEventsResponse._();
  ReadEventsResponse createEmptyInstance() => create();
  static $pb.PbList<ReadEventsResponse> createRepeated() =>
      $pb.PbList<ReadEventsResponse>();
  @$core.pragma('dart2js:noInline')
  static ReadEventsResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ReadEventsResponse>(create);
  static ReadEventsResponse? _defaultInstance;

  /// The events in this page, in cursor order.
  @$pb.TagNumber(1)
  $core.List<EventView> get events => $_getList(0);

  /// The cursor to pass as `after_cursor` for the next page.
  @$pb.TagNumber(2)
  $fixnum.Int64 get nextCursor => $_getI64(1);
  @$pb.TagNumber(2)
  set nextCursor($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasNextCursor() => $_has(1);
  @$pb.TagNumber(2)
  void clearNextCursor() => clearField(2);

  /// Whether more events follow this page.
  @$pb.TagNumber(3)
  $core.bool get hasMore => $_getBF(2);
  @$pb.TagNumber(3)
  set hasMore($core.bool v) {
    $_setBool(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHasMore() => $_has(2);
  @$pb.TagNumber(3)
  void clearHasMore() => clearField(3);

  /// When present, replace local state and resume from this snapshot's cursor.
  @$pb.TagNumber(4)
  $6.SessionView get resetSnapshot => $_getN(3);
  @$pb.TagNumber(4)
  set resetSnapshot($6.SessionView v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasResetSnapshot() => $_has(3);
  @$pb.TagNumber(4)
  void clearResetSnapshot() => clearField(4);
  @$pb.TagNumber(4)
  $6.SessionView ensureResetSnapshot() => $_ensure(3);

  /// Present when an advancing page reaches the current head.
  @$pb.TagNumber(5)
  $6.SessionView get headView => $_getN(4);
  @$pb.TagNumber(5)
  set headView($6.SessionView v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasHeadView() => $_has(4);
  @$pb.TagNumber(5)
  void clearHeadView() => clearField(5);
  @$pb.TagNumber(5)
  $6.SessionView ensureHeadView() => $_ensure(4);
}

enum EventView_Event {
  gameSelected,
  handStarted,
  cardsDealt,
  cardsPlayed,
  wager,
  handCompleted,
  chipEntry,
  sessionChanged,
  boardRevealed,
  ruleProgress,
  cardsRevealed,
  privateCardMove,
  notSet
}

/// One event in a session's log, with the state version it produced.
class EventView extends $pb.GeneratedMessage {
  factory EventView({
    $fixnum.Int64? cursor,
    $fixnum.Int64? stateVersion,
    $core.String? handId,
    GameSelected? gameSelected,
    HandStarted? handStarted,
    CardsDealt? cardsDealt,
    $1.PlayedCards? cardsPlayed,
    $2.BettingEvent? wager,
    HandCompleted? handCompleted,
    ChipEntry? chipEntry,
    SessionChanged? sessionChanged,
    $1.CardList? boardRevealed,
    RuleProgress? ruleProgress,
    CardsRevealed? cardsRevealed,
    PrivateCardMove? privateCardMove,
  }) {
    final $result = create();
    if (cursor != null) {
      $result.cursor = cursor;
    }
    if (stateVersion != null) {
      $result.stateVersion = stateVersion;
    }
    if (handId != null) {
      $result.handId = handId;
    }
    if (gameSelected != null) {
      $result.gameSelected = gameSelected;
    }
    if (handStarted != null) {
      $result.handStarted = handStarted;
    }
    if (cardsDealt != null) {
      $result.cardsDealt = cardsDealt;
    }
    if (cardsPlayed != null) {
      $result.cardsPlayed = cardsPlayed;
    }
    if (wager != null) {
      $result.wager = wager;
    }
    if (handCompleted != null) {
      $result.handCompleted = handCompleted;
    }
    if (chipEntry != null) {
      $result.chipEntry = chipEntry;
    }
    if (sessionChanged != null) {
      $result.sessionChanged = sessionChanged;
    }
    if (boardRevealed != null) {
      $result.boardRevealed = boardRevealed;
    }
    if (ruleProgress != null) {
      $result.ruleProgress = ruleProgress;
    }
    if (cardsRevealed != null) {
      $result.cardsRevealed = cardsRevealed;
    }
    if (privateCardMove != null) {
      $result.privateCardMove = privateCardMove;
    }
    return $result;
  }
  EventView._() : super();
  factory EventView.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory EventView.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static const $core.Map<$core.int, EventView_Event> _EventView_EventByTag = {
    4: EventView_Event.gameSelected,
    5: EventView_Event.handStarted,
    6: EventView_Event.cardsDealt,
    7: EventView_Event.cardsPlayed,
    8: EventView_Event.wager,
    9: EventView_Event.handCompleted,
    10: EventView_Event.chipEntry,
    11: EventView_Event.sessionChanged,
    12: EventView_Event.boardRevealed,
    13: EventView_Event.ruleProgress,
    14: EventView_Event.cardsRevealed,
    15: EventView_Event.privateCardMove,
    0: EventView_Event.notSet
  };
  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'EventView',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..oo(0, [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
    ..a<$fixnum.Int64>(1, _omitFieldNames ? '' : 'cursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'stateVersion', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOS(3, _omitFieldNames ? '' : 'handId')
    ..aOM<GameSelected>(4, _omitFieldNames ? '' : 'gameSelected',
        subBuilder: GameSelected.create)
    ..aOM<HandStarted>(5, _omitFieldNames ? '' : 'handStarted',
        subBuilder: HandStarted.create)
    ..aOM<CardsDealt>(6, _omitFieldNames ? '' : 'cardsDealt',
        subBuilder: CardsDealt.create)
    ..aOM<$1.PlayedCards>(7, _omitFieldNames ? '' : 'cardsPlayed',
        subBuilder: $1.PlayedCards.create)
    ..aOM<$2.BettingEvent>(8, _omitFieldNames ? '' : 'wager',
        subBuilder: $2.BettingEvent.create)
    ..aOM<HandCompleted>(9, _omitFieldNames ? '' : 'handCompleted',
        subBuilder: HandCompleted.create)
    ..aOM<ChipEntry>(10, _omitFieldNames ? '' : 'chipEntry',
        subBuilder: ChipEntry.create)
    ..aOM<SessionChanged>(11, _omitFieldNames ? '' : 'sessionChanged',
        subBuilder: SessionChanged.create)
    ..aOM<$1.CardList>(12, _omitFieldNames ? '' : 'boardRevealed',
        subBuilder: $1.CardList.create)
    ..aOM<RuleProgress>(13, _omitFieldNames ? '' : 'ruleProgress',
        subBuilder: RuleProgress.create)
    ..aOM<CardsRevealed>(14, _omitFieldNames ? '' : 'cardsRevealed',
        subBuilder: CardsRevealed.create)
    ..aOM<PrivateCardMove>(15, _omitFieldNames ? '' : 'privateCardMove',
        subBuilder: PrivateCardMove.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  EventView clone() => EventView()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  EventView copyWith(void Function(EventView) updates) =>
      super.copyWith((message) => updates(message as EventView)) as EventView;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static EventView create() => EventView._();
  EventView createEmptyInstance() => create();
  static $pb.PbList<EventView> createRepeated() => $pb.PbList<EventView>();
  @$core.pragma('dart2js:noInline')
  static EventView getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<EventView>(create);
  static EventView? _defaultInstance;

  EventView_Event whichEvent() => _EventView_EventByTag[$_whichOneof(0)]!;
  void clearEvent() => clearField($_whichOneof(0));

  /// The event's position in the log; strictly increasing per session.
  @$pb.TagNumber(1)
  $fixnum.Int64 get cursor => $_getI64(0);
  @$pb.TagNumber(1)
  set cursor($fixnum.Int64 v) {
    $_setInt64(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasCursor() => $_has(0);
  @$pb.TagNumber(1)
  void clearCursor() => clearField(1);

  /// The session state version after this event was applied.
  @$pb.TagNumber(2)
  $fixnum.Int64 get stateVersion => $_getI64(1);
  @$pb.TagNumber(2)
  set stateVersion($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasStateVersion() => $_has(1);
  @$pb.TagNumber(2)
  void clearStateVersion() => clearField(2);

  /// The hand this event belongs to, when it belongs to a hand.
  @$pb.TagNumber(3)
  $core.String get handId => $_getSZ(2);
  @$pb.TagNumber(3)
  set handId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHandId() => $_has(2);
  @$pb.TagNumber(3)
  void clearHandId() => clearField(3);

  /// A game was selected for the table.
  @$pb.TagNumber(4)
  GameSelected get gameSelected => $_getN(3);
  @$pb.TagNumber(4)
  set gameSelected(GameSelected v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasGameSelected() => $_has(3);
  @$pb.TagNumber(4)
  void clearGameSelected() => clearField(4);
  @$pb.TagNumber(4)
  GameSelected ensureGameSelected() => $_ensure(3);

  /// A hand started.
  @$pb.TagNumber(5)
  HandStarted get handStarted => $_getN(4);
  @$pb.TagNumber(5)
  set handStarted(HandStarted v) {
    setField(5, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasHandStarted() => $_has(4);
  @$pb.TagNumber(5)
  void clearHandStarted() => clearField(5);
  @$pb.TagNumber(5)
  HandStarted ensureHandStarted() => $_ensure(4);

  /// Cards were dealt to a member.
  @$pb.TagNumber(6)
  CardsDealt get cardsDealt => $_getN(5);
  @$pb.TagNumber(6)
  set cardsDealt(CardsDealt v) {
    setField(6, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasCardsDealt() => $_has(5);
  @$pb.TagNumber(6)
  void clearCardsDealt() => clearField(6);
  @$pb.TagNumber(6)
  CardsDealt ensureCardsDealt() => $_ensure(5);

  /// Cards were played.
  @$pb.TagNumber(7)
  $1.PlayedCards get cardsPlayed => $_getN(6);
  @$pb.TagNumber(7)
  set cardsPlayed($1.PlayedCards v) {
    setField(7, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasCardsPlayed() => $_has(6);
  @$pb.TagNumber(7)
  void clearCardsPlayed() => clearField(7);
  @$pb.TagNumber(7)
  $1.PlayedCards ensureCardsPlayed() => $_ensure(6);

  /// A wager was made.
  @$pb.TagNumber(8)
  $2.BettingEvent get wager => $_getN(7);
  @$pb.TagNumber(8)
  set wager($2.BettingEvent v) {
    setField(8, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasWager() => $_has(7);
  @$pb.TagNumber(8)
  void clearWager() => clearField(8);
  @$pb.TagNumber(8)
  $2.BettingEvent ensureWager() => $_ensure(7);

  /// A hand completed.
  @$pb.TagNumber(9)
  HandCompleted get handCompleted => $_getN(8);
  @$pb.TagNumber(9)
  set handCompleted(HandCompleted v) {
    setField(9, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasHandCompleted() => $_has(8);
  @$pb.TagNumber(9)
  void clearHandCompleted() => clearField(9);
  @$pb.TagNumber(9)
  HandCompleted ensureHandCompleted() => $_ensure(8);

  /// A chip ledger entry was recorded.
  @$pb.TagNumber(10)
  ChipEntry get chipEntry => $_getN(9);
  @$pb.TagNumber(10)
  set chipEntry(ChipEntry v) {
    setField(10, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasChipEntry() => $_has(9);
  @$pb.TagNumber(10)
  void clearChipEntry() => clearField(10);
  @$pb.TagNumber(10)
  ChipEntry ensureChipEntry() => $_ensure(9);

  /// The session itself changed (members, title or phase).
  @$pb.TagNumber(11)
  SessionChanged get sessionChanged => $_getN(10);
  @$pb.TagNumber(11)
  set sessionChanged(SessionChanged v) {
    setField(11, v);
  }

  @$pb.TagNumber(11)
  $core.bool hasSessionChanged() => $_has(10);
  @$pb.TagNumber(11)
  void clearSessionChanged() => clearField(11);
  @$pb.TagNumber(11)
  SessionChanged ensureSessionChanged() => $_ensure(10);

  /// Board cards were revealed.
  @$pb.TagNumber(12)
  $1.CardList get boardRevealed => $_getN(11);
  @$pb.TagNumber(12)
  set boardRevealed($1.CardList v) {
    setField(12, v);
  }

  @$pb.TagNumber(12)
  $core.bool hasBoardRevealed() => $_has(11);
  @$pb.TagNumber(12)
  void clearBoardRevealed() => clearField(12);
  @$pb.TagNumber(12)
  $1.CardList ensureBoardRevealed() => $_ensure(11);

  /// The hand's stage or acting member advanced.
  @$pb.TagNumber(13)
  RuleProgress get ruleProgress => $_getN(12);
  @$pb.TagNumber(13)
  set ruleProgress(RuleProgress v) {
    setField(13, v);
  }

  @$pb.TagNumber(13)
  $core.bool hasRuleProgress() => $_has(12);
  @$pb.TagNumber(13)
  void clearRuleProgress() => clearField(13);
  @$pb.TagNumber(13)
  RuleProgress ensureRuleProgress() => $_ensure(12);

  /// Cards were revealed.
  @$pb.TagNumber(14)
  CardsRevealed get cardsRevealed => $_getN(13);
  @$pb.TagNumber(14)
  set cardsRevealed(CardsRevealed v) {
    setField(14, v);
  }

  @$pb.TagNumber(14)
  $core.bool hasCardsRevealed() => $_has(13);
  @$pb.TagNumber(14)
  void clearCardsRevealed() => clearField(14);
  @$pb.TagNumber(14)
  CardsRevealed ensureCardsRevealed() => $_ensure(13);

  /// Cards moved privately between members.
  @$pb.TagNumber(15)
  PrivateCardMove get privateCardMove => $_getN(14);
  @$pb.TagNumber(15)
  set privateCardMove(PrivateCardMove v) {
    setField(15, v);
  }

  @$pb.TagNumber(15)
  $core.bool hasPrivateCardMove() => $_has(14);
  @$pb.TagNumber(15)
  void clearPrivateCardMove() => clearField(15);
  @$pb.TagNumber(15)
  PrivateCardMove ensurePrivateCardMove() => $_ensure(14);
}

/// A game was selected for the table, starting a new game run.
class GameSelected extends $pb.GeneratedMessage {
  factory GameSelected({
    $6.GameRules? rules,
    $core.String? gameRunId,
  }) {
    final $result = create();
    if (rules != null) {
      $result.rules = rules;
    }
    if (gameRunId != null) {
      $result.gameRunId = gameRunId;
    }
    return $result;
  }
  GameSelected._() : super();
  factory GameSelected.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GameSelected.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GameSelected',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<$6.GameRules>(1, _omitFieldNames ? '' : 'rules',
        subBuilder: $6.GameRules.create)
    ..aOS(2, _omitFieldNames ? '' : 'gameRunId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GameSelected clone() => GameSelected()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GameSelected copyWith(void Function(GameSelected) updates) =>
      super.copyWith((message) => updates(message as GameSelected))
          as GameSelected;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GameSelected create() => GameSelected._();
  GameSelected createEmptyInstance() => create();
  static $pb.PbList<GameSelected> createRepeated() =>
      $pb.PbList<GameSelected>();
  @$core.pragma('dart2js:noInline')
  static GameSelected getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GameSelected>(create);
  static GameSelected? _defaultInstance;

  /// The selected game's rules.
  @$pb.TagNumber(1)
  $6.GameRules get rules => $_getN(0);
  @$pb.TagNumber(1)
  set rules($6.GameRules v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRules() => $_has(0);
  @$pb.TagNumber(1)
  void clearRules() => clearField(1);
  @$pb.TagNumber(1)
  $6.GameRules ensureRules() => $_ensure(0);

  /// The identifier of the game run this selection starts.
  @$pb.TagNumber(2)
  $core.String get gameRunId => $_getSZ(1);
  @$pb.TagNumber(2)
  set gameRunId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasGameRunId() => $_has(1);
  @$pb.TagNumber(2)
  void clearGameRunId() => clearField(2);
}

/// Cards moved privately between members. Faces are visible only when the
/// pinned rule projection authorizes them.
class PrivateCardMove extends $pb.GeneratedMessage {
  factory PrivateCardMove({
    $core.String? memberId,
    $core.String? recipientMemberId,
    $core.int? count,
    $core.Iterable<$1.Card>? visibleCards,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (recipientMemberId != null) {
      $result.recipientMemberId = recipientMemberId;
    }
    if (count != null) {
      $result.count = count;
    }
    if (visibleCards != null) {
      $result.visibleCards.addAll(visibleCards);
    }
    return $result;
  }
  PrivateCardMove._() : super();
  factory PrivateCardMove.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory PrivateCardMove.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'PrivateCardMove',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..aOS(2, _omitFieldNames ? '' : 'recipientMemberId')
    ..a<$core.int>(3, _omitFieldNames ? '' : 'count', $pb.PbFieldType.OU3)
    ..pc<$1.Card>(4, _omitFieldNames ? '' : 'visibleCards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  PrivateCardMove clone() => PrivateCardMove()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  PrivateCardMove copyWith(void Function(PrivateCardMove) updates) =>
      super.copyWith((message) => updates(message as PrivateCardMove))
          as PrivateCardMove;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static PrivateCardMove create() => PrivateCardMove._();
  PrivateCardMove createEmptyInstance() => create();
  static $pb.PbList<PrivateCardMove> createRepeated() =>
      $pb.PbList<PrivateCardMove>();
  @$core.pragma('dart2js:noInline')
  static PrivateCardMove getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<PrivateCardMove>(create);
  static PrivateCardMove? _defaultInstance;

  /// The member who moved the cards.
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

  /// The member who received the cards, when the move has a recipient.
  @$pb.TagNumber(2)
  $core.String get recipientMemberId => $_getSZ(1);
  @$pb.TagNumber(2)
  set recipientMemberId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasRecipientMemberId() => $_has(1);
  @$pb.TagNumber(2)
  void clearRecipientMemberId() => clearField(2);

  /// How many cards moved.
  @$pb.TagNumber(3)
  $core.int get count => $_getIZ(2);
  @$pb.TagNumber(3)
  set count($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasCount() => $_has(2);
  @$pb.TagNumber(3)
  void clearCount() => clearField(3);

  /// Present only when the pinned rule projection authorizes these faces.
  @$pb.TagNumber(4)
  $core.List<$1.Card> get visibleCards => $_getList(3);
}

/// A hand started under these rules.
class HandStarted extends $pb.GeneratedMessage {
  factory HandStarted({
    $6.GameRules? rules,
    $core.List<$core.int>? shuffleCommitment,
  }) {
    final $result = create();
    if (rules != null) {
      $result.rules = rules;
    }
    if (shuffleCommitment != null) {
      $result.shuffleCommitment = shuffleCommitment;
    }
    return $result;
  }
  HandStarted._() : super();
  factory HandStarted.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HandStarted.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HandStarted',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<$6.GameRules>(1, _omitFieldNames ? '' : 'rules',
        subBuilder: $6.GameRules.create)
    ..a<$core.List<$core.int>>(
        2, _omitFieldNames ? '' : 'shuffleCommitment', $pb.PbFieldType.OY)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HandStarted clone() => HandStarted()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HandStarted copyWith(void Function(HandStarted) updates) =>
      super.copyWith((message) => updates(message as HandStarted))
          as HandStarted;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HandStarted create() => HandStarted._();
  HandStarted createEmptyInstance() => create();
  static $pb.PbList<HandStarted> createRepeated() => $pb.PbList<HandStarted>();
  @$core.pragma('dart2js:noInline')
  static HandStarted getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HandStarted>(create);
  static HandStarted? _defaultInstance;

  /// The rules of the hand.
  @$pb.TagNumber(1)
  $6.GameRules get rules => $_getN(0);
  @$pb.TagNumber(1)
  set rules($6.GameRules v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasRules() => $_has(0);
  @$pb.TagNumber(1)
  void clearRules() => clearField(1);
  @$pb.TagNumber(1)
  $6.GameRules ensureRules() => $_ensure(0);

  /// Commitment to the hand's shuffle, for later verification.
  @$pb.TagNumber(2)
  $core.List<$core.int> get shuffleCommitment => $_getN(1);
  @$pb.TagNumber(2)
  set shuffleCommitment($core.List<$core.int> v) {
    $_setBytes(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasShuffleCommitment() => $_has(1);
  @$pb.TagNumber(2)
  void clearShuffleCommitment() => clearField(2);
}

/// Cards were dealt to one member.
class CardsDealt extends $pb.GeneratedMessage {
  factory CardsDealt({
    $core.String? memberId,
    $core.int? count,
    $core.Iterable<$1.Card>? visibleCards,
  }) {
    final $result = create();
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (count != null) {
      $result.count = count;
    }
    if (visibleCards != null) {
      $result.visibleCards.addAll(visibleCards);
    }
    return $result;
  }
  CardsDealt._() : super();
  factory CardsDealt.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CardsDealt.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CardsDealt',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..a<$core.int>(2, _omitFieldNames ? '' : 'count', $pb.PbFieldType.OU3)
    ..pc<$1.Card>(3, _omitFieldNames ? '' : 'visibleCards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CardsDealt clone() => CardsDealt()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CardsDealt copyWith(void Function(CardsDealt) updates) =>
      super.copyWith((message) => updates(message as CardsDealt)) as CardsDealt;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CardsDealt create() => CardsDealt._();
  CardsDealt createEmptyInstance() => create();
  static $pb.PbList<CardsDealt> createRepeated() => $pb.PbList<CardsDealt>();
  @$core.pragma('dart2js:noInline')
  static CardsDealt getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CardsDealt>(create);
  static CardsDealt? _defaultInstance;

  /// The member who was dealt.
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

  /// How many cards were dealt.
  @$pb.TagNumber(2)
  $core.int get count => $_getIZ(1);
  @$pb.TagNumber(2)
  set count($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasCount() => $_has(1);
  @$pb.TagNumber(2)
  void clearCount() => clearField(2);

  /// Populated only for the receiving player.
  @$pb.TagNumber(3)
  $core.List<$1.Card> get visibleCards => $_getList(2);
}

/// Cards were revealed face-up.
class CardsRevealed extends $pb.GeneratedMessage {
  factory CardsRevealed({
    $core.String? memberId,
    $core.Iterable<$1.Card>? cards,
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
  CardsRevealed._() : super();
  factory CardsRevealed.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory CardsRevealed.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'CardsRevealed',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'memberId')
    ..pc<$1.Card>(2, _omitFieldNames ? '' : 'cards', $pb.PbFieldType.PM,
        subBuilder: $1.Card.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  CardsRevealed clone() => CardsRevealed()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  CardsRevealed copyWith(void Function(CardsRevealed) updates) =>
      super.copyWith((message) => updates(message as CardsRevealed))
          as CardsRevealed;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static CardsRevealed create() => CardsRevealed._();
  CardsRevealed createEmptyInstance() => create();
  static $pb.PbList<CardsRevealed> createRepeated() =>
      $pb.PbList<CardsRevealed>();
  @$core.pragma('dart2js:noInline')
  static CardsRevealed getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<CardsRevealed>(create);
  static CardsRevealed? _defaultInstance;

  /// The member whose cards were revealed.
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

  /// The revealed cards.
  @$pb.TagNumber(2)
  $core.List<$1.Card> get cards => $_getList(1);
}

/// The hand's stage advanced, or the acting member or trump changed.
class RuleProgress extends $pb.GeneratedMessage {
  factory RuleProgress({
    $core.String? stage,
    $core.String? actingMemberId,
    $1.Suit? trump,
  }) {
    final $result = create();
    if (stage != null) {
      $result.stage = stage;
    }
    if (actingMemberId != null) {
      $result.actingMemberId = actingMemberId;
    }
    if (trump != null) {
      $result.trump = trump;
    }
    return $result;
  }
  RuleProgress._() : super();
  factory RuleProgress.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory RuleProgress.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'RuleProgress',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'stage')
    ..aOS(2, _omitFieldNames ? '' : 'actingMemberId')
    ..e<$1.Suit>(3, _omitFieldNames ? '' : 'trump', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Suit.SUIT_UNSPECIFIED,
        valueOf: $1.Suit.valueOf,
        enumValues: $1.Suit.values)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  RuleProgress clone() => RuleProgress()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  RuleProgress copyWith(void Function(RuleProgress) updates) =>
      super.copyWith((message) => updates(message as RuleProgress))
          as RuleProgress;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static RuleProgress create() => RuleProgress._();
  RuleProgress createEmptyInstance() => create();
  static $pb.PbList<RuleProgress> createRepeated() =>
      $pb.PbList<RuleProgress>();
  @$core.pragma('dart2js:noInline')
  static RuleProgress getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<RuleProgress>(create);
  static RuleProgress? _defaultInstance;

  /// The new stage, documented per rule version.
  @$pb.TagNumber(1)
  $core.String get stage => $_getSZ(0);
  @$pb.TagNumber(1)
  set stage($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasStage() => $_has(0);
  @$pb.TagNumber(1)
  void clearStage() => clearField(1);

  /// The member to act now, when a member is to act.
  @$pb.TagNumber(2)
  $core.String get actingMemberId => $_getSZ(1);
  @$pb.TagNumber(2)
  set actingMemberId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasActingMemberId() => $_has(1);
  @$pb.TagNumber(2)
  void clearActingMemberId() => clearField(2);

  /// The trump suit, when trump is set.
  @$pb.TagNumber(3)
  $1.Suit get trump => $_getN(2);
  @$pb.TagNumber(3)
  set trump($1.Suit v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasTrump() => $_has(2);
  @$pb.TagNumber(3)
  void clearTrump() => clearField(3);
}

/// The session itself changed (members, title or phase).
class SessionChanged extends $pb.GeneratedMessage {
  factory SessionChanged() => create();
  SessionChanged._() : super();
  factory SessionChanged.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SessionChanged.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SessionChanged',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SessionChanged clone() => SessionChanged()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SessionChanged copyWith(void Function(SessionChanged) updates) =>
      super.copyWith((message) => updates(message as SessionChanged))
          as SessionChanged;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SessionChanged create() => SessionChanged._();
  SessionChanged createEmptyInstance() => create();
  static $pb.PbList<SessionChanged> createRepeated() =>
      $pb.PbList<SessionChanged>();
  @$core.pragma('dart2js:noInline')
  static SessionChanged getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SessionChanged>(create);
  static SessionChanged? _defaultInstance;
}

/// A hand completed; the result is in the summary.
class HandCompleted extends $pb.GeneratedMessage {
  factory HandCompleted({
    HandSummary? summary,
  }) {
    final $result = create();
    if (summary != null) {
      $result.summary = summary;
    }
    return $result;
  }
  HandCompleted._() : super();
  factory HandCompleted.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HandCompleted.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HandCompleted',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<HandSummary>(1, _omitFieldNames ? '' : 'summary',
        subBuilder: HandSummary.create)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HandCompleted clone() => HandCompleted()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HandCompleted copyWith(void Function(HandCompleted) updates) =>
      super.copyWith((message) => updates(message as HandCompleted))
          as HandCompleted;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HandCompleted create() => HandCompleted._();
  HandCompleted createEmptyInstance() => create();
  static $pb.PbList<HandCompleted> createRepeated() =>
      $pb.PbList<HandCompleted>();
  @$core.pragma('dart2js:noInline')
  static HandCompleted getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HandCompleted>(create);
  static HandCompleted? _defaultInstance;

  /// The completed hand's summary.
  @$pb.TagNumber(1)
  HandSummary get summary => $_getN(0);
  @$pb.TagNumber(1)
  set summary(HandSummary v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasSummary() => $_has(0);
  @$pb.TagNumber(1)
  void clearSummary() => clearField(1);
  @$pb.TagNumber(1)
  HandSummary ensureSummary() => $_ensure(0);
}

/// The result of one completed hand.
class HandSummary extends $pb.GeneratedMessage {
  factory HandSummary({
    $core.String? handId,
    $fixnum.Int64? handNumber,
    $6.GameRules? rules,
    HandOutcome? outcome,
    $core.Iterable<$1.MemberAmount>? awards,
    $core.Iterable<$1.GameScore>? scores,
    $core.String? gameRunId,
    $fixnum.Int64? completedAtUnixMs,
  }) {
    final $result = create();
    if (handId != null) {
      $result.handId = handId;
    }
    if (handNumber != null) {
      $result.handNumber = handNumber;
    }
    if (rules != null) {
      $result.rules = rules;
    }
    if (outcome != null) {
      $result.outcome = outcome;
    }
    if (awards != null) {
      $result.awards.addAll(awards);
    }
    if (scores != null) {
      $result.scores.addAll(scores);
    }
    if (gameRunId != null) {
      $result.gameRunId = gameRunId;
    }
    if (completedAtUnixMs != null) {
      $result.completedAtUnixMs = completedAtUnixMs;
    }
    return $result;
  }
  HandSummary._() : super();
  factory HandSummary.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory HandSummary.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'HandSummary',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'handId')
    ..a<$fixnum.Int64>(
        2, _omitFieldNames ? '' : 'handNumber', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOM<$6.GameRules>(3, _omitFieldNames ? '' : 'rules',
        subBuilder: $6.GameRules.create)
    ..e<HandOutcome>(4, _omitFieldNames ? '' : 'outcome', $pb.PbFieldType.OE,
        defaultOrMaker: HandOutcome.HAND_OUTCOME_UNSPECIFIED,
        valueOf: HandOutcome.valueOf,
        enumValues: HandOutcome.values)
    ..pc<$1.MemberAmount>(
        5, _omitFieldNames ? '' : 'awards', $pb.PbFieldType.PM,
        subBuilder: $1.MemberAmount.create)
    ..pc<$1.GameScore>(6, _omitFieldNames ? '' : 'scores', $pb.PbFieldType.PM,
        subBuilder: $1.GameScore.create)
    ..aOS(7, _omitFieldNames ? '' : 'gameRunId')
    ..a<$fixnum.Int64>(
        8, _omitFieldNames ? '' : 'completedAtUnixMs', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  HandSummary clone() => HandSummary()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  HandSummary copyWith(void Function(HandSummary) updates) =>
      super.copyWith((message) => updates(message as HandSummary))
          as HandSummary;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static HandSummary create() => HandSummary._();
  HandSummary createEmptyInstance() => create();
  static $pb.PbList<HandSummary> createRepeated() => $pb.PbList<HandSummary>();
  @$core.pragma('dart2js:noInline')
  static HandSummary getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<HandSummary>(create);
  static HandSummary? _defaultInstance;

  /// The hand's identifier.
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

  /// The hand's number within the session, in play order.
  @$pb.TagNumber(2)
  $fixnum.Int64 get handNumber => $_getI64(1);
  @$pb.TagNumber(2)
  set handNumber($fixnum.Int64 v) {
    $_setInt64(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasHandNumber() => $_has(1);
  @$pb.TagNumber(2)
  void clearHandNumber() => clearField(2);

  /// The rules the hand was played under.
  @$pb.TagNumber(3)
  $6.GameRules get rules => $_getN(2);
  @$pb.TagNumber(3)
  set rules($6.GameRules v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasRules() => $_has(2);
  @$pb.TagNumber(3)
  void clearRules() => clearField(3);
  @$pb.TagNumber(3)
  $6.GameRules ensureRules() => $_ensure(2);

  /// How the hand ended.
  @$pb.TagNumber(4)
  HandOutcome get outcome => $_getN(3);
  @$pb.TagNumber(4)
  set outcome(HandOutcome v) {
    setField(4, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasOutcome() => $_has(3);
  @$pb.TagNumber(4)
  void clearOutcome() => clearField(4);

  /// Chip awards for this hand, per member.
  @$pb.TagNumber(5)
  $core.List<$1.MemberAmount> get awards => $_getList(4);

  /// Scores for this hand, shared by the members listed in each score.
  @$pb.TagNumber(6)
  $core.List<$1.GameScore> get scores => $_getList(5);

  /// The identifier of the game run this hand belongs to.
  @$pb.TagNumber(7)
  $core.String get gameRunId => $_getSZ(6);
  @$pb.TagNumber(7)
  set gameRunId($core.String v) {
    $_setString(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasGameRunId() => $_has(6);
  @$pb.TagNumber(7)
  void clearGameRunId() => clearField(7);

  /// When the hand completed, as Unix milliseconds.
  @$pb.TagNumber(8)
  $fixnum.Int64 get completedAtUnixMs => $_getI64(7);
  @$pb.TagNumber(8)
  set completedAtUnixMs($fixnum.Int64 v) {
    $_setInt64(7, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasCompletedAtUnixMs() => $_has(7);
  @$pb.TagNumber(8)
  void clearCompletedAtUnixMs() => clearField(8);
}

/// One entry in a session's chip ledger.
class ChipEntry extends $pb.GeneratedMessage {
  factory ChipEntry({
    $core.String? entryId,
    $core.String? sessionId,
    $core.String? handId,
    $core.String? memberId,
    $fixnum.Int64? delta,
    $fixnum.Int64? balanceAfter,
    $core.String? reason,
    ChipEntryKind? kind,
    $fixnum.Int64? eventCursor,
    $core.String? actorMemberId,
  }) {
    final $result = create();
    if (entryId != null) {
      $result.entryId = entryId;
    }
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (handId != null) {
      $result.handId = handId;
    }
    if (memberId != null) {
      $result.memberId = memberId;
    }
    if (delta != null) {
      $result.delta = delta;
    }
    if (balanceAfter != null) {
      $result.balanceAfter = balanceAfter;
    }
    if (reason != null) {
      $result.reason = reason;
    }
    if (kind != null) {
      $result.kind = kind;
    }
    if (eventCursor != null) {
      $result.eventCursor = eventCursor;
    }
    if (actorMemberId != null) {
      $result.actorMemberId = actorMemberId;
    }
    return $result;
  }
  ChipEntry._() : super();
  factory ChipEntry.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ChipEntry.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ChipEntry',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'entryId')
    ..aOS(2, _omitFieldNames ? '' : 'sessionId')
    ..aOS(3, _omitFieldNames ? '' : 'handId')
    ..aOS(4, _omitFieldNames ? '' : 'memberId')
    ..a<$fixnum.Int64>(5, _omitFieldNames ? '' : 'delta', $pb.PbFieldType.OS6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..a<$fixnum.Int64>(
        6, _omitFieldNames ? '' : 'balanceAfter', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOS(7, _omitFieldNames ? '' : 'reason')
    ..e<ChipEntryKind>(8, _omitFieldNames ? '' : 'kind', $pb.PbFieldType.OE,
        defaultOrMaker: ChipEntryKind.CHIP_ENTRY_KIND_UNSPECIFIED,
        valueOf: ChipEntryKind.valueOf,
        enumValues: ChipEntryKind.values)
    ..a<$fixnum.Int64>(
        9, _omitFieldNames ? '' : 'eventCursor', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..aOS(10, _omitFieldNames ? '' : 'actorMemberId')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ChipEntry clone() => ChipEntry()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ChipEntry copyWith(void Function(ChipEntry) updates) =>
      super.copyWith((message) => updates(message as ChipEntry)) as ChipEntry;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ChipEntry create() => ChipEntry._();
  ChipEntry createEmptyInstance() => create();
  static $pb.PbList<ChipEntry> createRepeated() => $pb.PbList<ChipEntry>();
  @$core.pragma('dart2js:noInline')
  static ChipEntry getDefault() =>
      _defaultInstance ??= $pb.GeneratedMessage.$_defaultFor<ChipEntry>(create);
  static ChipEntry? _defaultInstance;

  /// The entry's identifier.
  @$pb.TagNumber(1)
  $core.String get entryId => $_getSZ(0);
  @$pb.TagNumber(1)
  set entryId($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasEntryId() => $_has(0);
  @$pb.TagNumber(1)
  void clearEntryId() => clearField(1);

  /// The session this entry belongs to.
  @$pb.TagNumber(2)
  $core.String get sessionId => $_getSZ(1);
  @$pb.TagNumber(2)
  set sessionId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasSessionId() => $_has(1);
  @$pb.TagNumber(2)
  void clearSessionId() => clearField(2);

  /// The hand this entry belongs to, when it belongs to a hand.
  @$pb.TagNumber(3)
  $core.String get handId => $_getSZ(2);
  @$pb.TagNumber(3)
  set handId($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasHandId() => $_has(2);
  @$pb.TagNumber(3)
  void clearHandId() => clearField(3);

  /// The member whose balance changed.
  @$pb.TagNumber(4)
  $core.String get memberId => $_getSZ(3);
  @$pb.TagNumber(4)
  set memberId($core.String v) {
    $_setString(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasMemberId() => $_has(3);
  @$pb.TagNumber(4)
  void clearMemberId() => clearField(4);

  /// The signed chip change; negative for a loss or payment.
  @$pb.TagNumber(5)
  $fixnum.Int64 get delta => $_getI64(4);
  @$pb.TagNumber(5)
  set delta($fixnum.Int64 v) {
    $_setInt64(4, v);
  }

  @$pb.TagNumber(5)
  $core.bool hasDelta() => $_has(4);
  @$pb.TagNumber(5)
  void clearDelta() => clearField(5);

  /// The member's balance after this entry was applied.
  @$pb.TagNumber(6)
  $fixnum.Int64 get balanceAfter => $_getI64(5);
  @$pb.TagNumber(6)
  set balanceAfter($fixnum.Int64 v) {
    $_setInt64(5, v);
  }

  @$pb.TagNumber(6)
  $core.bool hasBalanceAfter() => $_has(5);
  @$pb.TagNumber(6)
  void clearBalanceAfter() => clearField(6);

  /// Human-readable reason for the entry.
  @$pb.TagNumber(7)
  $core.String get reason => $_getSZ(6);
  @$pb.TagNumber(7)
  set reason($core.String v) {
    $_setString(6, v);
  }

  @$pb.TagNumber(7)
  $core.bool hasReason() => $_has(6);
  @$pb.TagNumber(7)
  void clearReason() => clearField(7);

  /// Why the entry was recorded.
  @$pb.TagNumber(8)
  ChipEntryKind get kind => $_getN(7);
  @$pb.TagNumber(8)
  set kind(ChipEntryKind v) {
    setField(8, v);
  }

  @$pb.TagNumber(8)
  $core.bool hasKind() => $_has(7);
  @$pb.TagNumber(8)
  void clearKind() => clearField(8);

  /// The event cursor of the event that recorded this entry.
  @$pb.TagNumber(9)
  $fixnum.Int64 get eventCursor => $_getI64(8);
  @$pb.TagNumber(9)
  set eventCursor($fixnum.Int64 v) {
    $_setInt64(8, v);
  }

  @$pb.TagNumber(9)
  $core.bool hasEventCursor() => $_has(8);
  @$pb.TagNumber(9)
  void clearEventCursor() => clearField(9);

  /// The member who acted: the acting leader for a host adjustment, the
  /// member themselves for their own commit or refund. Absent for system
  /// entries (settlement awards), where no member acted.
  @$pb.TagNumber(10)
  $core.String get actorMemberId => $_getSZ(9);
  @$pb.TagNumber(10)
  set actorMemberId($core.String v) {
    $_setString(9, v);
  }

  @$pb.TagNumber(10)
  $core.bool hasActorMemberId() => $_has(9);
  @$pb.TagNumber(10)
  void clearActorMemberId() => clearField(10);
}

/// Request for the caller's sessions, in session-ID order, page by page.
/// Clients sort each page by `updated_at_unix_ms` for newest-first display.
class ListMySessionsRequest extends $pb.GeneratedMessage {
  factory ListMySessionsRequest({
    $core.String? pageToken,
    $core.int? pageSize,
  }) {
    final $result = create();
    if (pageToken != null) {
      $result.pageToken = pageToken;
    }
    if (pageSize != null) {
      $result.pageSize = pageSize;
    }
    return $result;
  }
  ListMySessionsRequest._() : super();
  factory ListMySessionsRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListMySessionsRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListMySessionsRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'pageToken')
    ..a<$core.int>(2, _omitFieldNames ? '' : 'pageSize', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListMySessionsRequest clone() =>
      ListMySessionsRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListMySessionsRequest copyWith(
          void Function(ListMySessionsRequest) updates) =>
      super.copyWith((message) => updates(message as ListMySessionsRequest))
          as ListMySessionsRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListMySessionsRequest create() => ListMySessionsRequest._();
  ListMySessionsRequest createEmptyInstance() => create();
  static $pb.PbList<ListMySessionsRequest> createRepeated() =>
      $pb.PbList<ListMySessionsRequest>();
  @$core.pragma('dart2js:noInline')
  static ListMySessionsRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListMySessionsRequest>(create);
  static ListMySessionsRequest? _defaultInstance;

  /// Opaque page token from a previous response; empty for the first page.
  @$pb.TagNumber(1)
  $core.String get pageToken => $_getSZ(0);
  @$pb.TagNumber(1)
  set pageToken($core.String v) {
    $_setString(0, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasPageToken() => $_has(0);
  @$pb.TagNumber(1)
  void clearPageToken() => clearField(1);

  /// Default 50, maximum 100; larger values are clamped by the server.
  @$pb.TagNumber(2)
  $core.int get pageSize => $_getIZ(1);
  @$pb.TagNumber(2)
  set pageSize($core.int v) {
    $_setUnsignedInt32(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPageSize() => $_has(1);
  @$pb.TagNumber(2)
  void clearPageSize() => clearField(2);
}

/// Response to listing the caller's sessions.
class ListMySessionsResponse extends $pb.GeneratedMessage {
  factory ListMySessionsResponse({
    $core.Iterable<SessionSummary>? sessions,
    $core.String? nextPageToken,
  }) {
    final $result = create();
    if (sessions != null) {
      $result.sessions.addAll(sessions);
    }
    if (nextPageToken != null) {
      $result.nextPageToken = nextPageToken;
    }
    return $result;
  }
  ListMySessionsResponse._() : super();
  factory ListMySessionsResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListMySessionsResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListMySessionsResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<SessionSummary>(
        1, _omitFieldNames ? '' : 'sessions', $pb.PbFieldType.PM,
        subBuilder: SessionSummary.create)
    ..aOS(2, _omitFieldNames ? '' : 'nextPageToken')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListMySessionsResponse clone() =>
      ListMySessionsResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListMySessionsResponse copyWith(
          void Function(ListMySessionsResponse) updates) =>
      super.copyWith((message) => updates(message as ListMySessionsResponse))
          as ListMySessionsResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListMySessionsResponse create() => ListMySessionsResponse._();
  ListMySessionsResponse createEmptyInstance() => create();
  static $pb.PbList<ListMySessionsResponse> createRepeated() =>
      $pb.PbList<ListMySessionsResponse>();
  @$core.pragma('dart2js:noInline')
  static ListMySessionsResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListMySessionsResponse>(create);
  static ListMySessionsResponse? _defaultInstance;

  /// The sessions in this page.
  @$pb.TagNumber(1)
  $core.List<SessionSummary> get sessions => $_getList(0);

  /// Opaque token for the next page; empty when there are no more pages.
  @$pb.TagNumber(2)
  $core.String get nextPageToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set nextPageToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasNextPageToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearNextPageToken() => clearField(2);
}

/// A session in a list: identity, title, phase and last activity.
class SessionSummary extends $pb.GeneratedMessage {
  factory SessionSummary({
    $core.String? sessionId,
    $core.String? title,
    $1.Phase? phase,
    $fixnum.Int64? updatedAtUnixMs,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (title != null) {
      $result.title = title;
    }
    if (phase != null) {
      $result.phase = phase;
    }
    if (updatedAtUnixMs != null) {
      $result.updatedAtUnixMs = updatedAtUnixMs;
    }
    return $result;
  }
  SessionSummary._() : super();
  factory SessionSummary.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory SessionSummary.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'SessionSummary',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'title')
    ..e<$1.Phase>(3, _omitFieldNames ? '' : 'phase', $pb.PbFieldType.OE,
        defaultOrMaker: $1.Phase.PHASE_UNSPECIFIED,
        valueOf: $1.Phase.valueOf,
        enumValues: $1.Phase.values)
    ..a<$fixnum.Int64>(
        4, _omitFieldNames ? '' : 'updatedAtUnixMs', $pb.PbFieldType.OU6,
        defaultOrMaker: $fixnum.Int64.ZERO)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  SessionSummary clone() => SessionSummary()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  SessionSummary copyWith(void Function(SessionSummary) updates) =>
      super.copyWith((message) => updates(message as SessionSummary))
          as SessionSummary;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static SessionSummary create() => SessionSummary._();
  SessionSummary createEmptyInstance() => create();
  static $pb.PbList<SessionSummary> createRepeated() =>
      $pb.PbList<SessionSummary>();
  @$core.pragma('dart2js:noInline')
  static SessionSummary getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<SessionSummary>(create);
  static SessionSummary? _defaultInstance;

  /// The session's identifier.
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

  /// The table's title.
  @$pb.TagNumber(2)
  $core.String get title => $_getSZ(1);
  @$pb.TagNumber(2)
  set title($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasTitle() => $_has(1);
  @$pb.TagNumber(2)
  void clearTitle() => clearField(2);

  /// The session's lifecycle phase.
  @$pb.TagNumber(3)
  $1.Phase get phase => $_getN(2);
  @$pb.TagNumber(3)
  set phase($1.Phase v) {
    setField(3, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPhase() => $_has(2);
  @$pb.TagNumber(3)
  void clearPhase() => clearField(3);

  /// When the session was last updated, as Unix milliseconds.
  /// 0 for a table created before activity times were recorded.
  @$pb.TagNumber(4)
  $fixnum.Int64 get updatedAtUnixMs => $_getI64(3);
  @$pb.TagNumber(4)
  set updatedAtUnixMs($fixnum.Int64 v) {
    $_setInt64(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasUpdatedAtUnixMs() => $_has(3);
  @$pb.TagNumber(4)
  void clearUpdatedAtUnixMs() => clearField(4);
}

/// Request for the hands of a session, newest first, page by page. The
/// hand in progress is included, with outcome HAND_OUTCOME_UNSPECIFIED.
class ListHandsRequest extends $pb.GeneratedMessage {
  factory ListHandsRequest({
    $core.String? sessionId,
    $core.String? pageToken,
    $core.int? pageSize,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (pageToken != null) {
      $result.pageToken = pageToken;
    }
    if (pageSize != null) {
      $result.pageSize = pageSize;
    }
    return $result;
  }
  ListHandsRequest._() : super();
  factory ListHandsRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListHandsRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListHandsRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'pageToken')
    ..a<$core.int>(3, _omitFieldNames ? '' : 'pageSize', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListHandsRequest clone() => ListHandsRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListHandsRequest copyWith(void Function(ListHandsRequest) updates) =>
      super.copyWith((message) => updates(message as ListHandsRequest))
          as ListHandsRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListHandsRequest create() => ListHandsRequest._();
  ListHandsRequest createEmptyInstance() => create();
  static $pb.PbList<ListHandsRequest> createRepeated() =>
      $pb.PbList<ListHandsRequest>();
  @$core.pragma('dart2js:noInline')
  static ListHandsRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListHandsRequest>(create);
  static ListHandsRequest? _defaultInstance;

  /// The session whose hands to list.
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

  /// Opaque page token from a previous response; empty for the first page.
  @$pb.TagNumber(2)
  $core.String get pageToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set pageToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPageToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearPageToken() => clearField(2);

  /// Default 50, maximum 100; larger values are clamped by the server.
  @$pb.TagNumber(3)
  $core.int get pageSize => $_getIZ(2);
  @$pb.TagNumber(3)
  set pageSize($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPageSize() => $_has(2);
  @$pb.TagNumber(3)
  void clearPageSize() => clearField(3);
}

/// Response to listing a session's hands.
class ListHandsResponse extends $pb.GeneratedMessage {
  factory ListHandsResponse({
    $core.Iterable<HandSummary>? hands,
    $core.String? nextPageToken,
  }) {
    final $result = create();
    if (hands != null) {
      $result.hands.addAll(hands);
    }
    if (nextPageToken != null) {
      $result.nextPageToken = nextPageToken;
    }
    return $result;
  }
  ListHandsResponse._() : super();
  factory ListHandsResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListHandsResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListHandsResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<HandSummary>(1, _omitFieldNames ? '' : 'hands', $pb.PbFieldType.PM,
        subBuilder: HandSummary.create)
    ..aOS(2, _omitFieldNames ? '' : 'nextPageToken')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListHandsResponse clone() => ListHandsResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListHandsResponse copyWith(void Function(ListHandsResponse) updates) =>
      super.copyWith((message) => updates(message as ListHandsResponse))
          as ListHandsResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListHandsResponse create() => ListHandsResponse._();
  ListHandsResponse createEmptyInstance() => create();
  static $pb.PbList<ListHandsResponse> createRepeated() =>
      $pb.PbList<ListHandsResponse>();
  @$core.pragma('dart2js:noInline')
  static ListHandsResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListHandsResponse>(create);
  static ListHandsResponse? _defaultInstance;

  /// The hands in this page.
  @$pb.TagNumber(1)
  $core.List<HandSummary> get hands => $_getList(0);

  /// Opaque token for the next page; empty when there are no more pages.
  @$pb.TagNumber(2)
  $core.String get nextPageToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set nextPageToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasNextPageToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearNextPageToken() => clearField(2);
}

/// Request for one hand's summary and a page of its events.
class GetHandRequest extends $pb.GeneratedMessage {
  factory GetHandRequest({
    $core.String? sessionId,
    $core.String? handId,
    $core.String? pageToken,
    $core.int? pageSize,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (handId != null) {
      $result.handId = handId;
    }
    if (pageToken != null) {
      $result.pageToken = pageToken;
    }
    if (pageSize != null) {
      $result.pageSize = pageSize;
    }
    return $result;
  }
  GetHandRequest._() : super();
  factory GetHandRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetHandRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetHandRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'handId')
    ..aOS(3, _omitFieldNames ? '' : 'pageToken')
    ..a<$core.int>(4, _omitFieldNames ? '' : 'pageSize', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetHandRequest clone() => GetHandRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetHandRequest copyWith(void Function(GetHandRequest) updates) =>
      super.copyWith((message) => updates(message as GetHandRequest))
          as GetHandRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetHandRequest create() => GetHandRequest._();
  GetHandRequest createEmptyInstance() => create();
  static $pb.PbList<GetHandRequest> createRepeated() =>
      $pb.PbList<GetHandRequest>();
  @$core.pragma('dart2js:noInline')
  static GetHandRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetHandRequest>(create);
  static GetHandRequest? _defaultInstance;

  /// The session the hand belongs to.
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

  /// The hand to fetch.
  @$pb.TagNumber(2)
  $core.String get handId => $_getSZ(1);
  @$pb.TagNumber(2)
  set handId($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasHandId() => $_has(1);
  @$pb.TagNumber(2)
  void clearHandId() => clearField(2);

  /// Opaque page token from a previous response; empty for the first page.
  @$pb.TagNumber(3)
  $core.String get pageToken => $_getSZ(2);
  @$pb.TagNumber(3)
  set pageToken($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPageToken() => $_has(2);
  @$pb.TagNumber(3)
  void clearPageToken() => clearField(3);

  /// Default 50, maximum 100; larger values are clamped by the server.
  @$pb.TagNumber(4)
  $core.int get pageSize => $_getIZ(3);
  @$pb.TagNumber(4)
  set pageSize($core.int v) {
    $_setUnsignedInt32(3, v);
  }

  @$pb.TagNumber(4)
  $core.bool hasPageSize() => $_has(3);
  @$pb.TagNumber(4)
  void clearPageSize() => clearField(4);
}

/// Response to fetching one hand: its summary and a page of its events.
class GetHandResponse extends $pb.GeneratedMessage {
  factory GetHandResponse({
    HandSummary? hand,
    $core.Iterable<EventView>? events,
    $core.String? nextPageToken,
  }) {
    final $result = create();
    if (hand != null) {
      $result.hand = hand;
    }
    if (events != null) {
      $result.events.addAll(events);
    }
    if (nextPageToken != null) {
      $result.nextPageToken = nextPageToken;
    }
    return $result;
  }
  GetHandResponse._() : super();
  factory GetHandResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory GetHandResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'GetHandResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOM<HandSummary>(1, _omitFieldNames ? '' : 'hand',
        subBuilder: HandSummary.create)
    ..pc<EventView>(2, _omitFieldNames ? '' : 'events', $pb.PbFieldType.PM,
        subBuilder: EventView.create)
    ..aOS(3, _omitFieldNames ? '' : 'nextPageToken')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  GetHandResponse clone() => GetHandResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  GetHandResponse copyWith(void Function(GetHandResponse) updates) =>
      super.copyWith((message) => updates(message as GetHandResponse))
          as GetHandResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static GetHandResponse create() => GetHandResponse._();
  GetHandResponse createEmptyInstance() => create();
  static $pb.PbList<GetHandResponse> createRepeated() =>
      $pb.PbList<GetHandResponse>();
  @$core.pragma('dart2js:noInline')
  static GetHandResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<GetHandResponse>(create);
  static GetHandResponse? _defaultInstance;

  /// The hand's summary.
  @$pb.TagNumber(1)
  HandSummary get hand => $_getN(0);
  @$pb.TagNumber(1)
  set hand(HandSummary v) {
    setField(1, v);
  }

  @$pb.TagNumber(1)
  $core.bool hasHand() => $_has(0);
  @$pb.TagNumber(1)
  void clearHand() => clearField(1);
  @$pb.TagNumber(1)
  HandSummary ensureHand() => $_ensure(0);

  /// The hand's events in this page, in cursor order.
  @$pb.TagNumber(2)
  $core.List<EventView> get events => $_getList(1);

  /// Opaque token for the next page; empty when there are no more pages.
  @$pb.TagNumber(3)
  $core.String get nextPageToken => $_getSZ(2);
  @$pb.TagNumber(3)
  set nextPageToken($core.String v) {
    $_setString(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasNextPageToken() => $_has(2);
  @$pb.TagNumber(3)
  void clearNextPageToken() => clearField(3);
}

/// Request for a session's chip ledger entries, page by page.
class ListChipEntriesRequest extends $pb.GeneratedMessage {
  factory ListChipEntriesRequest({
    $core.String? sessionId,
    $core.String? pageToken,
    $core.int? pageSize,
  }) {
    final $result = create();
    if (sessionId != null) {
      $result.sessionId = sessionId;
    }
    if (pageToken != null) {
      $result.pageToken = pageToken;
    }
    if (pageSize != null) {
      $result.pageSize = pageSize;
    }
    return $result;
  }
  ListChipEntriesRequest._() : super();
  factory ListChipEntriesRequest.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListChipEntriesRequest.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListChipEntriesRequest',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..aOS(1, _omitFieldNames ? '' : 'sessionId')
    ..aOS(2, _omitFieldNames ? '' : 'pageToken')
    ..a<$core.int>(3, _omitFieldNames ? '' : 'pageSize', $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListChipEntriesRequest clone() =>
      ListChipEntriesRequest()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListChipEntriesRequest copyWith(
          void Function(ListChipEntriesRequest) updates) =>
      super.copyWith((message) => updates(message as ListChipEntriesRequest))
          as ListChipEntriesRequest;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListChipEntriesRequest create() => ListChipEntriesRequest._();
  ListChipEntriesRequest createEmptyInstance() => create();
  static $pb.PbList<ListChipEntriesRequest> createRepeated() =>
      $pb.PbList<ListChipEntriesRequest>();
  @$core.pragma('dart2js:noInline')
  static ListChipEntriesRequest getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListChipEntriesRequest>(create);
  static ListChipEntriesRequest? _defaultInstance;

  /// The session whose entries to list.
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

  /// Opaque page token from a previous response; empty for the first page.
  @$pb.TagNumber(2)
  $core.String get pageToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set pageToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasPageToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearPageToken() => clearField(2);

  /// Default 50, maximum 100; larger values are clamped by the server.
  @$pb.TagNumber(3)
  $core.int get pageSize => $_getIZ(2);
  @$pb.TagNumber(3)
  set pageSize($core.int v) {
    $_setUnsignedInt32(2, v);
  }

  @$pb.TagNumber(3)
  $core.bool hasPageSize() => $_has(2);
  @$pb.TagNumber(3)
  void clearPageSize() => clearField(3);
}

/// Response to listing a session's chip entries.
class ListChipEntriesResponse extends $pb.GeneratedMessage {
  factory ListChipEntriesResponse({
    $core.Iterable<ChipEntry>? entries,
    $core.String? nextPageToken,
  }) {
    final $result = create();
    if (entries != null) {
      $result.entries.addAll(entries);
    }
    if (nextPageToken != null) {
      $result.nextPageToken = nextPageToken;
    }
    return $result;
  }
  ListChipEntriesResponse._() : super();
  factory ListChipEntriesResponse.fromBuffer($core.List<$core.int> i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromBuffer(i, r);
  factory ListChipEntriesResponse.fromJson($core.String i,
          [$pb.ExtensionRegistry r = $pb.ExtensionRegistry.EMPTY]) =>
      create()..mergeFromJson(i, r);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'ListChipEntriesResponse',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'dekki.card.v1'),
      createEmptyInstance: create)
    ..pc<ChipEntry>(1, _omitFieldNames ? '' : 'entries', $pb.PbFieldType.PM,
        subBuilder: ChipEntry.create)
    ..aOS(2, _omitFieldNames ? '' : 'nextPageToken')
    ..hasRequiredFields = false;

  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.deepCopy] instead. '
      'Will be removed in next major version')
  ListChipEntriesResponse clone() =>
      ListChipEntriesResponse()..mergeFromMessage(this);
  @$core.Deprecated('Using this can add significant overhead to your binary. '
      'Use [GeneratedMessageGenericExtensions.rebuild] instead. '
      'Will be removed in next major version')
  ListChipEntriesResponse copyWith(
          void Function(ListChipEntriesResponse) updates) =>
      super.copyWith((message) => updates(message as ListChipEntriesResponse))
          as ListChipEntriesResponse;

  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  static ListChipEntriesResponse create() => ListChipEntriesResponse._();
  ListChipEntriesResponse createEmptyInstance() => create();
  static $pb.PbList<ListChipEntriesResponse> createRepeated() =>
      $pb.PbList<ListChipEntriesResponse>();
  @$core.pragma('dart2js:noInline')
  static ListChipEntriesResponse getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<ListChipEntriesResponse>(create);
  static ListChipEntriesResponse? _defaultInstance;

  /// The entries in this page.
  @$pb.TagNumber(1)
  $core.List<ChipEntry> get entries => $_getList(0);

  /// Opaque token for the next page; empty when there are no more pages.
  @$pb.TagNumber(2)
  $core.String get nextPageToken => $_getSZ(1);
  @$pb.TagNumber(2)
  set nextPageToken($core.String v) {
    $_setString(1, v);
  }

  @$pb.TagNumber(2)
  $core.bool hasNextPageToken() => $_has(1);
  @$pb.TagNumber(2)
  void clearNextPageToken() => clearField(2);
}

const _omitFieldNames = $core.bool.fromEnvironment('protobuf.omit_field_names');
const _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
