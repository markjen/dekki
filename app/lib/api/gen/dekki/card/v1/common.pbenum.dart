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

import 'package:protobuf/protobuf.dart' as $pb;

/// The games a table can run. The value selects which per-game rules
/// message in GameRules carries the run's settings.
class Game extends $pb.ProtobufEnum {
  static const Game GAME_UNSPECIFIED =
      Game._(0, _omitEnumNames ? '' : 'GAME_UNSPECIFIED');
  static const Game GAME_TEXAS_HOLD_EM =
      Game._(1, _omitEnumNames ? '' : 'GAME_TEXAS_HOLD_EM');
  static const Game GAME_HEARTS =
      Game._(2, _omitEnumNames ? '' : 'GAME_HEARTS');
  static const Game GAME_BIG_TWO =
      Game._(3, _omitEnumNames ? '' : 'GAME_BIG_TWO');
  static const Game GAME_EUCHRE =
      Game._(4, _omitEnumNames ? '' : 'GAME_EUCHRE');

  static const $core.List<Game> values = <Game>[
    GAME_UNSPECIFIED,
    GAME_TEXAS_HOLD_EM,
    GAME_HEARTS,
    GAME_BIG_TWO,
    GAME_EUCHRE,
  ];

  static final $core.Map<$core.int, Game> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static Game? valueOf($core.int value) => _byValue[value];

  const Game._($core.int v, $core.String n) : super(v, n);
}

/// A card rank. The numeric value is the rank's face value: 2 through 14,
/// where 11 is Jack, 12 Queen, 13 King and 14 Ace. Game modules may order
/// ranks differently (Big Two plays 2 high); the value itself is neutral.
class Rank extends $pb.ProtobufEnum {
  static const Rank RANK_UNSPECIFIED =
      Rank._(0, _omitEnumNames ? '' : 'RANK_UNSPECIFIED');
  static const Rank RANK_TWO = Rank._(2, _omitEnumNames ? '' : 'RANK_TWO');
  static const Rank RANK_THREE = Rank._(3, _omitEnumNames ? '' : 'RANK_THREE');
  static const Rank RANK_FOUR = Rank._(4, _omitEnumNames ? '' : 'RANK_FOUR');
  static const Rank RANK_FIVE = Rank._(5, _omitEnumNames ? '' : 'RANK_FIVE');
  static const Rank RANK_SIX = Rank._(6, _omitEnumNames ? '' : 'RANK_SIX');
  static const Rank RANK_SEVEN = Rank._(7, _omitEnumNames ? '' : 'RANK_SEVEN');
  static const Rank RANK_EIGHT = Rank._(8, _omitEnumNames ? '' : 'RANK_EIGHT');
  static const Rank RANK_NINE = Rank._(9, _omitEnumNames ? '' : 'RANK_NINE');
  static const Rank RANK_TEN = Rank._(10, _omitEnumNames ? '' : 'RANK_TEN');
  static const Rank RANK_JACK = Rank._(11, _omitEnumNames ? '' : 'RANK_JACK');
  static const Rank RANK_QUEEN = Rank._(12, _omitEnumNames ? '' : 'RANK_QUEEN');
  static const Rank RANK_KING = Rank._(13, _omitEnumNames ? '' : 'RANK_KING');
  static const Rank RANK_ACE = Rank._(14, _omitEnumNames ? '' : 'RANK_ACE');

  static const $core.List<Rank> values = <Rank>[
    RANK_UNSPECIFIED,
    RANK_TWO,
    RANK_THREE,
    RANK_FOUR,
    RANK_FIVE,
    RANK_SIX,
    RANK_SEVEN,
    RANK_EIGHT,
    RANK_NINE,
    RANK_TEN,
    RANK_JACK,
    RANK_QUEEN,
    RANK_KING,
    RANK_ACE,
  ];

  static final $core.Map<$core.int, Rank> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static Rank? valueOf($core.int value) => _byValue[value];

  const Rank._($core.int v, $core.String n) : super(v, n);
}

/// A card suit.
class Suit extends $pb.ProtobufEnum {
  static const Suit SUIT_UNSPECIFIED =
      Suit._(0, _omitEnumNames ? '' : 'SUIT_UNSPECIFIED');
  static const Suit SUIT_CLUBS = Suit._(1, _omitEnumNames ? '' : 'SUIT_CLUBS');
  static const Suit SUIT_DIAMONDS =
      Suit._(2, _omitEnumNames ? '' : 'SUIT_DIAMONDS');
  static const Suit SUIT_HEARTS =
      Suit._(3, _omitEnumNames ? '' : 'SUIT_HEARTS');
  static const Suit SUIT_SPADES =
      Suit._(4, _omitEnumNames ? '' : 'SUIT_SPADES');

  static const $core.List<Suit> values = <Suit>[
    SUIT_UNSPECIFIED,
    SUIT_CLUBS,
    SUIT_DIAMONDS,
    SUIT_HEARTS,
    SUIT_SPADES,
  ];

  static final $core.Map<$core.int, Suit> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static Suit? valueOf($core.int value) => _byValue[value];

  const Suit._($core.int v, $core.String n) : super(v, n);
}

/// Where a session's authoritative state lives.
class Authority extends $pb.ProtobufEnum {
  static const Authority AUTHORITY_UNSPECIFIED =
      Authority._(0, _omitEnumNames ? '' : 'AUTHORITY_UNSPECIFIED');
  static const Authority AUTHORITY_CLOUD =
      Authority._(1, _omitEnumNames ? '' : 'AUTHORITY_CLOUD');
  static const Authority AUTHORITY_LOCAL =
      Authority._(2, _omitEnumNames ? '' : 'AUTHORITY_LOCAL');

  static const $core.List<Authority> values = <Authority>[
    AUTHORITY_UNSPECIFIED,
    AUTHORITY_CLOUD,
    AUTHORITY_LOCAL,
  ];

  static final $core.Map<$core.int, Authority> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static Authority? valueOf($core.int value) => _byValue[value];

  const Authority._($core.int v, $core.String n) : super(v, n);
}

/// The lifecycle phase of a session.
class Phase extends $pb.ProtobufEnum {
  static const Phase PHASE_UNSPECIFIED =
      Phase._(0, _omitEnumNames ? '' : 'PHASE_UNSPECIFIED');
  static const Phase PHASE_BETWEEN_HANDS =
      Phase._(1, _omitEnumNames ? '' : 'PHASE_BETWEEN_HANDS');
  static const Phase PHASE_PLAYING =
      Phase._(2, _omitEnumNames ? '' : 'PHASE_PLAYING');
  static const Phase PHASE_ARCHIVED =
      Phase._(3, _omitEnumNames ? '' : 'PHASE_ARCHIVED');

  static const $core.List<Phase> values = <Phase>[
    PHASE_UNSPECIFIED,
    PHASE_BETWEEN_HANDS,
    PHASE_PLAYING,
    PHASE_ARCHIVED,
  ];

  static final $core.Map<$core.int, Phase> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static Phase? valueOf($core.int value) => _byValue[value];

  const Phase._($core.int v, $core.String n) : super(v, n);
}

/// The machine-readable reason for a domain error. Carried in ErrorInfo;
/// clients key on this value, not on the human-readable message.
class ErrorReason extends $pb.ProtobufEnum {
  static const ErrorReason ERROR_REASON_UNSPECIFIED =
      ErrorReason._(0, _omitEnumNames ? '' : 'ERROR_REASON_UNSPECIFIED');
  static const ErrorReason ERROR_REASON_STALE_VERSION =
      ErrorReason._(1, _omitEnumNames ? '' : 'ERROR_REASON_STALE_VERSION');
  static const ErrorReason ERROR_REASON_NOT_YOUR_TURN =
      ErrorReason._(2, _omitEnumNames ? '' : 'ERROR_REASON_NOT_YOUR_TURN');
  static const ErrorReason ERROR_REASON_ILLEGAL_CARD =
      ErrorReason._(3, _omitEnumNames ? '' : 'ERROR_REASON_ILLEGAL_CARD');
  static const ErrorReason ERROR_REASON_INVITE_INACTIVE =
      ErrorReason._(4, _omitEnumNames ? '' : 'ERROR_REASON_INVITE_INACTIVE');
  static const ErrorReason ERROR_REASON_RATE_LIMITED =
      ErrorReason._(5, _omitEnumNames ? '' : 'ERROR_REASON_RATE_LIMITED');
  static const ErrorReason ERROR_REASON_INVALID_PHASE =
      ErrorReason._(6, _omitEnumNames ? '' : 'ERROR_REASON_INVALID_PHASE');
  static const ErrorReason ERROR_REASON_NOT_AUTHORIZED =
      ErrorReason._(7, _omitEnumNames ? '' : 'ERROR_REASON_NOT_AUTHORIZED');
  static const ErrorReason ERROR_REASON_IDEMPOTENCY_CONFLICT = ErrorReason._(
      8, _omitEnumNames ? '' : 'ERROR_REASON_IDEMPOTENCY_CONFLICT');
  static const ErrorReason ERROR_REASON_ILLEGAL_WAGER =
      ErrorReason._(9, _omitEnumNames ? '' : 'ERROR_REASON_ILLEGAL_WAGER');
  static const ErrorReason ERROR_REASON_AUTHORITY_UNAVAILABLE = ErrorReason._(
      10, _omitEnumNames ? '' : 'ERROR_REASON_AUTHORITY_UNAVAILABLE');
  static const ErrorReason ERROR_REASON_INVALID_NAME =
      ErrorReason._(11, _omitEnumNames ? '' : 'ERROR_REASON_INVALID_NAME');
  static const ErrorReason ERROR_REASON_BLOCKED_MEMBER =
      ErrorReason._(12, _omitEnumNames ? '' : 'ERROR_REASON_BLOCKED_MEMBER');

  static const $core.List<ErrorReason> values = <ErrorReason>[
    ERROR_REASON_UNSPECIFIED,
    ERROR_REASON_STALE_VERSION,
    ERROR_REASON_NOT_YOUR_TURN,
    ERROR_REASON_ILLEGAL_CARD,
    ERROR_REASON_INVITE_INACTIVE,
    ERROR_REASON_RATE_LIMITED,
    ERROR_REASON_INVALID_PHASE,
    ERROR_REASON_NOT_AUTHORIZED,
    ERROR_REASON_IDEMPOTENCY_CONFLICT,
    ERROR_REASON_ILLEGAL_WAGER,
    ERROR_REASON_AUTHORITY_UNAVAILABLE,
    ERROR_REASON_INVALID_NAME,
    ERROR_REASON_BLOCKED_MEMBER,
  ];

  static final $core.Map<$core.int, ErrorReason> _byValue =
      $pb.ProtobufEnum.initByValue(values);
  static ErrorReason? valueOf($core.int value) => _byValue[value];

  const ErrorReason._($core.int v, $core.String n) : super(v, n);
}

const _omitEnumNames = $core.bool.fromEnvironment('protobuf.omit_enum_names');
