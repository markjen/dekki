// Public entry point for the `dekki` TypeScript starter client (#96).
// The generated message types live under ./gen; re-export the ones the
// client surface uses so callers do not import generated paths directly.

export { DekkiClient, DekkiError } from './client';
export type { ApplyOptions, DekkiClientOptions, PollOptions } from './client';
export {
  card,
  chooseHeartsCard,
  formatCard,
  heartsPoints,
  heartsRules,
} from './hearts-bot';
export {
  chooseEuchreCard,
  chooseEuchreDiscard,
  chooseTrumpSuit,
  euchreRules,
  shouldOrderUp,
} from './euchre-bot';
export {
  bigTwoBeats,
  bigTwoCardKey,
  bigTwoCategory,
  bigTwoRankValue,
  bigTwoRules,
  bigTwoSuitValue,
  chooseBigTwoPlay,
  classifyBigTwo,
  enumerateBigTwoCombinations,
  sortBigTwoCards,
} from './bigtwo-bot';
export { chooseHoldemAction, holdemRules } from './holdem-bot';
export type { HoldemBotAction } from './holdem-bot';
export { Game, Phase, Rank, Suit } from './gen/dekki/card/v1/common_pb';
export type { Card, ErrorInfo } from './gen/dekki/card/v1/common_pb';
export { ReportReason } from './gen/dekki/card/v1/table_pb';
export type {
  BlockMemberRequest,
  BlockMemberResponse,
  CreateSessionResponse,
  GameRules,
  GetRuleCatalogResponse,
  GetSessionResponse,
  JoinSessionResponse,
  ReportNameRequest,
  ReportNameResponse,
  ResolveInviteResponse,
  SessionView,
  UnblockMemberRequest,
  UnblockMemberResponse,
} from './gen/dekki/card/v1/table_pb';
export {
  AdjustKind,
  ApplyCommandRequestSchema,
  SetReadySchema,
  TurnCommandSchema,
} from './gen/dekki/card/v1/commands_pb';
export type {
  AdjustStack,
  BulkAdjustStack,
  ApplyCommandRequest,
  ApplyCommandResponse,
  SetReady,
  TurnCommand,
} from './gen/dekki/card/v1/commands_pb';
export { ChipEntryKind, HandOutcome } from './gen/dekki/card/v1/history_pb';
export type {
  ChipEntry,
  EventView,
  GetHandRequest,
  GetHandResponse,
  HandSummary,
  ListChipEntriesRequest,
  ListChipEntriesResponse,
  ListHandsRequest,
  ListHandsResponse,
  ListMySessionsRequest,
  ListMySessionsResponse,
  ReadEventsResponse,
  SessionSummary,
} from './gen/dekki/card/v1/history_pb';
