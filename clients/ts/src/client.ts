// A small public client for the Dekki table service (#96).
//
// It wraps the generated protobuf messages (clients/ts/src/gen, produced by
// `buf generate api` from api/dekki/card/v1/*.proto) with the three things
// every caller needs: a Bearer token, request-ID retention for idempotent
// retries, cursor polling over ReadEvents, and Connect error decoding that
// surfaces the server's ErrorInfo detail instead of a bare HTTP status.
//
// Transport is Connect unary over HTTP with binary protobuf bodies, the same
// shape the #54 interop fixture exercises in src/interop.ts. No generated
// service stub is needed: each RPC is a POST to
// /dekki.card.v1.CardTableService/<Method>.
//
// This client only depends on the public proto, never on app internals.

import {
  create,
  fromBinary,
  toBinary,
  type DescMessage,
  type MessageInitShape,
  type MessageShape,
} from '@bufbuild/protobuf';
import { EmptySchema } from './gen/dekki/card/v1/common_pb';
import { ErrorInfoSchema, type ErrorInfo } from './gen/dekki/card/v1/common_pb';
import {
  AdjustStackSchema,
  ApplyCommandRequestSchema,
  ApplyCommandResponseSchema,
  TurnCommandSchema,
  type AdjustKind,
  type ApplyCommandResponse,
} from './gen/dekki/card/v1/commands_pb';
import {
  BlockMemberRequestSchema,
  BlockMemberResponseSchema,
  CreateSessionRequestSchema,
  CreateSessionResponseSchema,
  GetRuleCatalogRequestSchema,
  GetRuleCatalogResponseSchema,
  GetSessionRequestSchema,
  GetSessionResponseSchema,
  JoinSessionRequestSchema,
  JoinSessionResponseSchema,
  ReportNameRequestSchema,
  ReportNameResponseSchema,
  ResolveInviteRequestSchema,
  ResolveInviteResponseSchema,
  UnblockMemberRequestSchema,
  UnblockMemberResponseSchema,
  type BlockMemberResponse,
  type CreateSessionResponse,
  type GameRules,
  type GetRuleCatalogResponse,
  type GetSessionResponse,
  type JoinSessionResponse,
  type ReportNameResponse,
  type ReportReason,
  type ResolveInviteResponse,
  type SessionView,
  type UnblockMemberResponse,
} from './gen/dekki/card/v1/table_pb';
import {
  GetHandRequestSchema,
  GetHandResponseSchema,
  ListChipEntriesRequestSchema,
  ListChipEntriesResponseSchema,
  ListHandsRequestSchema,
  ListHandsResponseSchema,
  ListMySessionsRequestSchema,
  ListMySessionsResponseSchema,
  ReadEventsRequestSchema,
  ReadEventsResponseSchema,
  type EventView,
  type GetHandResponse,
  type ListChipEntriesResponse,
  type ListHandsResponse,
  type ListMySessionsResponse,
  type ReadEventsResponse,
} from './gen/dekki/card/v1/history_pb';

export type { ErrorInfo };

/// A failed Connect call, decoded from the server's JSON error envelope.
///
/// `code` is the Connect code (`invalid_argument`, `unimplemented`, ...);
/// `details` carries the decoded `dekki.card.v1.ErrorInfo` entries, whose
/// metadata names the RPC and the blocker (for example an unimplemented
/// slice). Use `errorInfo` for the first detail, if any.
export class DekkiError extends Error {
  readonly httpStatus: number;
  readonly code: string;
  readonly details: ErrorInfo[];

  constructor(httpStatus: number, code: string, message: string, details: ErrorInfo[]) {
    super(message === '' ? code : message);
    this.name = 'DekkiError';
    this.httpStatus = httpStatus;
    this.code = code;
    this.details = details;
  }

  get errorInfo(): ErrorInfo | undefined {
    return this.details[0];
  }
}

export interface DekkiClientOptions {
  /** Bearer token sent as `Authorization: Bearer <token>`. */
  token?: string;
  /** Fetch implementation; defaults to the global `fetch`. */
  fetch?: typeof fetch;
}

export interface ApplyOptions {
  /** Idempotency key. Generated when omitted; pass your own to retry safely. */
  requestId?: string;
  /**
   * The state version the caller last saw, for optimistic concurrency: the
   * server refuses the command when the session has moved on, naming the
   * current version in the ErrorInfo detail. Defaults to 0, which is the
   * fresh-session version — pass the last committed version (from the
   * previous response or GetSession) for later commands.
   */
  expectedStateVersion?: bigint;
  /**
   * Authority epoch the session must be at (0 is the fresh-session epoch;
   * it advances when the authority moves, for example on restore). Pass
   * the epoch from the caller's latest view for later commands.
   */
  authorityEpoch?: bigint;
  /**
   * Expected turn token for system timeout actions. Defaults to 0, which
   * means no turn-token check applies; real turn tokens are per-hand
   * sequence numbers starting at 1, so a timeout action passes the token
   * of the turn it is timing out.
   */
  expectedTurnToken?: bigint;
}

export interface PollOptions {
  /** Cursor to resume after; defaults to the session head (0). */
  afterCursor?: bigint;
  /** Delay between empty polls, in milliseconds. Defaults to 500. */
  intervalMs?: number;
  /** Abort the poll. The promise resolves with the last cursor seen. */
  signal?: AbortSignal;
  /** Called for each event, in cursor order. Return false to stop polling. */
  onEvent: (event: EventView) => boolean | void;
  /** Replace local state with this snapshot. Polling waits for this callback. */
  onReset?: (snapshot: SessionView) => void | Promise<void>;
}

function decodeErrorDetail(detail: unknown): ErrorInfo | undefined {
  if (typeof detail !== 'object' || detail === null) {
    return undefined;
  }
  const { type, value } = detail as { type?: unknown; value?: unknown };
  if (type !== 'dekki.card.v1.ErrorInfo' || typeof value !== 'string') {
    return undefined;
  }
  try {
    // Connect sends standard base64, which may omit padding.
    const bytes = Uint8Array.from(atob(value), (char) => char.charCodeAt(0));
    return fromBinary(ErrorInfoSchema, bytes);
  } catch {
    // A malformed detail should not hide the rest of the error response.
    return undefined;
  }
}

async function dekkiErrorFromResponse(
  response: Response,
  signal?: AbortSignal,
): Promise<DekkiError> {
  let code = 'unknown';
  let message = '';
  let details: ErrorInfo[] = [];
  try {
    const body: unknown = await response.json();
    if (typeof body === 'object' && body !== null) {
      const { code: rawCode, message: rawMessage, details: rawDetails } = body as {
        code?: unknown;
        message?: unknown;
        details?: unknown;
      };
      if (typeof rawCode === 'string') {
        code = rawCode;
      }
      if (typeof rawMessage === 'string') {
        message = rawMessage;
      }
      if (Array.isArray(rawDetails)) {
        details = rawDetails
          .map(decodeErrorDetail)
          .filter((d): d is ErrorInfo => d !== undefined);
      }
    }
  } catch (error) {
    // Cancellation during the error-body read is not a malformed body:
    // let it propagate so the caller can resolve with the last cursor.
    if (isCancellation(error, signal)) {
      throw error;
    }
    // A malformed error body still exposes its HTTP status and code.
  }
  return new DekkiError(response.status, code, message, details);
}

/// True when `error` is how native fetch reports the poll signal's
/// cancellation: the signal's own reason (a custom error passed to
/// `abort(reason)`, or the TimeoutError from `AbortSignal.timeout`), or a
/// plain AbortError while the signal is aborted.
function isCancellation(error: unknown, signal: AbortSignal | undefined): boolean {
  if (signal === undefined || !signal.aborted) {
    return false;
  }
  if (error === signal.reason) {
    return true;
  }
  return (
    typeof error === 'object' &&
    error !== null &&
    'name' in error &&
    ((error as { name?: unknown }).name === 'AbortError' ||
      (error as { name?: unknown }).name === 'TimeoutError')
  );
}

function newRequestId(): string {
  const cryptoObject = globalThis.crypto;
  if (cryptoObject !== undefined && typeof cryptoObject.randomUUID === 'function') {
    return cryptoObject.randomUUID();
  }
  // Fallback for runtimes without crypto.randomUUID.
  return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (char) => {
    const random = Math.floor(Math.random() * 16);
    return (char === 'x' ? random : (random & 0x3) | 0x8).toString(16);
  });
}

/// The Dekki table-service client.
///
/// ```ts
/// const dekki = new DekkiClient('http://127.0.0.1:8080', { token: 'test:alice' });
/// const { session } = await dekki.createSession({ title: 'Friday Hearts', displayName: 'Alice' });
/// ```
export class DekkiClient {
  private readonly baseUrl: string;
  private token: string | undefined;
  private readonly fetchImpl: typeof fetch;

  constructor(baseUrl: string, options: DekkiClientOptions = {}) {
    this.baseUrl = baseUrl.replace(/\/+$/, '');
    this.token = options.token;
    this.fetchImpl = options.fetch ?? fetch;
  }

  /** Replace the Bearer token (for example after a re-login). */
  setToken(token: string | undefined): void {
    this.token = token;
  }

  private async call<Req extends DescMessage, Res extends DescMessage>(
    method: string,
    requestSchema: Req,
    request: MessageInitShape<Req>,
    responseSchema: Res,
    signal?: AbortSignal,
  ): Promise<MessageShape<Res>> {
    const url = `${this.baseUrl}/dekki.card.v1.CardTableService/${method}`;
    const headers: Record<string, string> = {
      'Content-Type': 'application/proto',
      'Connect-Protocol-Version': '1',
    };
    if (this.token !== undefined) {
      headers['Authorization'] = `Bearer ${this.token}`;
    }
    const response = await this.fetchImpl(url, {
      method: 'POST',
      headers,
      body: new Uint8Array(toBinary(requestSchema, create(requestSchema, request))),
      ...(signal === undefined ? {} : { signal }),
    });
    if (response.status !== 200) {
      throw await dekkiErrorFromResponse(response, signal);
    }
    return fromBinary(responseSchema, new Uint8Array(await response.arrayBuffer()));
  }

  /** The rule catalog: one option per game, with player counts and defaults. */
  getRuleCatalog(): Promise<GetRuleCatalogResponse> {
    return this.call(
      'GetRuleCatalog',
      GetRuleCatalogRequestSchema,
      {},
      GetRuleCatalogResponseSchema,
    );
  }

  /**
   * Create a table as its owner. The returned `joinCode` is the live
   * invite code for the table (only the owner sees it); the session ID
   * is the stable handle either way.
   *
   * The request ID is the idempotency key: reusing it with the same command
   * replays the original receipt instead of creating a second table.
   */
  createSession(input: {
    title: string;
    displayName: string;
    requestId?: string;
  }): Promise<CreateSessionResponse> {
    return this.call(
      'CreateSession',
      CreateSessionRequestSchema,
      {
        requestId: input.requestId ?? newRequestId(),
        title: input.title,
        displayName: input.displayName,
      },
      CreateSessionResponseSchema,
    );
  }

  /**
   * Resolve a join code to its table title without joining. A code
   * that is wrong, rotated or expired answers `failed_precondition` /
   * `INVITE_INACTIVE`.
   */
  resolveInvite(joinCode: string): Promise<ResolveInviteResponse> {
    return this.call(
      'ResolveInvite',
      ResolveInviteRequestSchema,
      { joinCode },
      ResolveInviteResponseSchema,
    );
  }

  /**
   * Join a table with a join code. A guess against an unknown code
   * answers `failed_precondition` / `INVITE_INACTIVE`; exceeding the
   * per-code or per-IP failure budget answers `resource_exhausted` /
   * `RATE_LIMITED`.
   */
  joinSession(input: {
    joinCode: string;
    displayName: string;
    requestId?: string;
  }): Promise<JoinSessionResponse> {
    return this.call(
      'JoinSession',
      JoinSessionRequestSchema,
      {
        requestId: input.requestId ?? newRequestId(),
        joinCode: input.joinCode,
        displayName: input.displayName,
      },
      JoinSessionResponseSchema,
    );
  }

  /** The authorized view of a session for the caller's token. */
  getSession(sessionId: string): Promise<GetSessionResponse> {
    return this.call(
      'GetSession',
      GetSessionRequestSchema,
      { sessionId },
      GetSessionResponseSchema,
    );
  }

  /** Apply one command; see `selectGame`, `startHand` and `act` for the common ones. */
  applyCommand(
    request: MessageInitShape<typeof ApplyCommandRequestSchema>,
  ): Promise<ApplyCommandResponse> {
    return this.call(
      'ApplyCommand',
      ApplyCommandRequestSchema,
      request,
      ApplyCommandResponseSchema,
    );
  }

  /** Pin the game (and rules version) for the next run. */
  selectGame(
    sessionId: string,
    rules: GameRules,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'selectGame', value: rules },
    });
  }

  /**
   * Mark the caller ready (or not) for the next hand. A lobby signal
   * only; it never gates a hand start.
   */
  setReady(
    sessionId: string,
    ready: boolean,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'setReady', value: { ready } },
    });
  }

  /** Start a hand under the selected game. */
  startHand(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'startHand', value: create(EmptySchema, {}) },
    });
  }

  /**
   * Seat a member at a numbered seat, or move them back to the rail when
   * `seatNumber` is omitted. Leader only, except that a seated member may
   * move themselves to the rail between hands.
   */
  setSeat(
    sessionId: string,
    memberId: string,
    seatNumber?: number,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: {
        case: 'setSeat',
        value: seatNumber === undefined ? { memberId } : { memberId, seatNumber },
      },
    });
  }

  /**
   * Take a turn action inside the active hand: exactly one per-game slot
   * of `turn` is set, naming the hand it belongs to. Pass
   * `expectedTurnToken` only for a system timeout action; ordinary play
   * leaves it unset (no turn-token check).
   */
  act(
    sessionId: string,
    turn: MessageInitShape<typeof TurnCommandSchema>,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'act', value: turn },
    });
  }

  /** Settle a finished hand: the hand's points move into the run scores. */
  endHand(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'endHand', value: create(EmptySchema, {}) },
    });
  }

  /**
   * Leave the session: immediately when idle, or retire when the
   * current hand ends.
   */
  leaveSession(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'leaveSession', value: create(EmptySchema, {}) },
    });
  }

  /**
   * Invalidate the active invite and issue the next epoch. Owner only;
   * the previous join code stops resolving and joining.
   */
  rotateInvite(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'rotateInvite', value: create(EmptySchema, {}) },
    });
  }

  /** Archive the table. Owner only, between hands. */
  archive(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'archive', value: create(EmptySchema, {}) },
    });
  }

  /** Reopen an archived table with a fresh invite epoch. Owner only. */
  restore(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'restore', value: create(EmptySchema, {}) },
    });
  }

  /**
   * Restore every funded member's stack to the table's default stack.
   * Leader only, between hands; refused when no default stack is set.
   */
  resetChips(sessionId: string, options: ApplyOptions = {}): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'resetChips', value: create(EmptySchema, {}) },
    });
  }

  /**
   * Move the dealer button to `seatNumber`, the flow seat (1-based, in
   * hand order). Leader only, available in any phase; the moved seat is
   * the rotation origin for the next deal.
   */
  moveDeal(
    sessionId: string,
    seatNumber: number,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'moveDeal', value: { seatNumber } },
    });
  }

  /**
   * Set the default stack for newly funded players to `stack`. Leader
   * only, between hands; moves no chips. This is the stack `resetChips`
   * restores funded members to.
   */
  setDefaultStack(
    sessionId: string,
    stack: bigint,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'setDefaultStack', value: stack },
    });
  }

  /**
   * Remove another member (`memberId`) from the session. Owner only,
   * between hands; the removed member becomes retired (no seat, no live
   * views, frozen stack) and rejoining needs a fresh invite and a new ID.
   */
  removeMember(
    sessionId: string,
    memberId: string,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: { case: 'removeMember', value: { memberId } },
    });
  }

  /**
   * Grant, correct or remove chips for one member (`memberId`): `delta`
   * is the signed chip change, `reason` the host's required note
   * (recorded as the ledger reason), and `kind` must match the sign of
   * `delta` (grant positive, correction either sign, removal negative).
   * Leader only, between hands.
   */
  adjustStack(
    sessionId: string,
    memberId: string,
    delta: bigint,
    reason: string,
    kind: AdjustKind,
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: {
        case: 'adjustStack',
        value: { memberId, delta, reason, kind },
      },
    });
  }

  /**
   * Apply several host stack adjustments atomically: `adjustments` is
   * the ordered batch (each entry as in `adjustStack`), applied as a
   * whole or refused as a whole. Must be non-empty, at most 100
   * entries. Leader only, between hands.
   */
  bulkAdjustStack(
    sessionId: string,
    adjustments: MessageInitShape<typeof AdjustStackSchema>[],
    options: ApplyOptions = {},
  ): Promise<ApplyCommandResponse> {
    return this.applyCommand({
      sessionId,
      requestId: options.requestId ?? newRequestId(),
      expectedStateVersion: options.expectedStateVersion ?? 0n,
      authorityEpoch: options.authorityEpoch ?? 0n,
      expectedTurnToken: options.expectedTurnToken ?? 0n,
      command: {
        case: 'bulkAdjustStack',
        value: { adjustments },
      },
    });
  }

  /**
   * Page the caller's own sessions (their Recent tables), newest first.
   * Pass the previous page's `nextPageToken` as `pageToken` to continue;
   * an empty `nextPageToken` means there are no more pages. `pageSize`
   * defaults to 50; the server clamps larger values to 100.
   *
   * The server currently answers `unimplemented` until the store gains
   * enumeration (#86).
   */
  listMySessions(
    options: { pageToken?: string; pageSize?: number } = {},
  ): Promise<ListMySessionsResponse> {
    return this.call(
      'ListMySessions',
      ListMySessionsRequestSchema,
      {
        pageToken: options.pageToken ?? '',
        pageSize: options.pageSize ?? 50,
      },
      ListMySessionsResponseSchema,
    );
  }

  /**
   * Page a session's hand summaries, newest first. The hand in
   * progress is included, with outcome `HandOutcome.UNSPECIFIED`.
   * Pass the previous page's `nextPageToken` as `pageToken` to
   * continue; an empty `nextPageToken` means there are no more
   * pages. `pageSize` defaults to 50; the server clamps larger
   * values to 100.
   */
  listHands(
    sessionId: string,
    options: { pageToken?: string; pageSize?: number } = {},
  ): Promise<ListHandsResponse> {
    return this.call(
      'ListHands',
      ListHandsRequestSchema,
      {
        sessionId,
        pageToken: options.pageToken ?? '',
        pageSize: options.pageSize ?? 50,
      },
      ListHandsResponseSchema,
    );
  }

  /**
   * Fetch one hand's summary and a page of its events, in cursor
   * order. Pass the previous page's `nextPageToken` as `pageToken`
   * to continue; an empty `nextPageToken` means there are no more
   * pages. `pageSize` defaults to 50; the server clamps larger
   * values to 100.
   */
  getHand(
    sessionId: string,
    handId: string,
    options: { pageToken?: string; pageSize?: number } = {},
  ): Promise<GetHandResponse> {
    return this.call(
      'GetHand',
      GetHandRequestSchema,
      {
        sessionId,
        handId,
        pageToken: options.pageToken ?? '',
        pageSize: options.pageSize ?? 50,
      },
      GetHandResponseSchema,
    );
  }

  /**
   * Page a session's chip ledger entries. Pass the previous page's
   * `nextPageToken` as `pageToken` to continue; an empty
   * `nextPageToken` means there are no more pages. `pageSize`
   * defaults to 50; the server clamps larger values to 100.
   */
  listChipEntries(
    sessionId: string,
    options: { pageToken?: string; pageSize?: number } = {},
  ): Promise<ListChipEntriesResponse> {
    return this.call(
      'ListChipEntries',
      ListChipEntriesRequestSchema,
      {
        sessionId,
        pageToken: options.pageToken ?? '',
        pageSize: options.pageSize ?? 50,
      },
      ListChipEntriesResponseSchema,
    );
  }

  /**
   * Report a member's display name, or the table title when
   * `reportedMemberId` is omitted. `detail` is free text, at most 500
   * characters. The request ID is the idempotency key: reusing it with
   * the same report replays the original receipt instead of recording a
   * second report. Returns the recorded report's ID.
   */
  reportName(input: {
    sessionId: string;
    reportedMemberId?: string;
    reason: ReportReason;
    detail?: string;
    requestId?: string;
  }): Promise<ReportNameResponse> {
    return this.call(
      'ReportName',
      ReportNameRequestSchema,
      {
        requestId: input.requestId ?? newRequestId(),
        sessionId: input.sessionId,
        reportedMemberId: input.reportedMemberId ?? '',
        reason: input.reason,
        detail: input.detail ?? '',
      },
      ReportNameResponseSchema,
    );
  }

  /**
   * Block a member of a session. Blocking is per-account, not
   * per-table: the caller blocks the principal bound to `memberId` on
   * this session. A blocked member is hidden from the caller's Recent
   * tables, and neither side can join a new table where the other is
   * already a member. Blocking never removes anyone already seated
   * and is not visible to the blocked member. Re-blocking is a no-op.
   * The request ID is the idempotency key; the operation is naturally
   * idempotent, so retrying returns the same resulting state.
   * Returns the resulting block state.
   */
  blockMember(input: {
    sessionId: string;
    memberId: string;
    requestId?: string;
  }): Promise<BlockMemberResponse> {
    return this.call(
      'BlockMember',
      BlockMemberRequestSchema,
      {
        requestId: input.requestId ?? newRequestId(),
        sessionId: input.sessionId,
        memberId: input.memberId,
      },
      BlockMemberResponseSchema,
    );
  }

  /**
   * Unblock a member the caller previously blocked. Unblocking a
   * member who is not blocked is a no-op. The request ID is the
   * idempotency key; the operation is naturally idempotent, so
   * retrying returns the same resulting state. Returns the resulting
   * block state.
   */
  unblockMember(input: {
    sessionId: string;
    memberId: string;
    requestId?: string;
  }): Promise<UnblockMemberResponse> {
    return this.call(
      'UnblockMember',
      UnblockMemberRequestSchema,
      {
        requestId: input.requestId ?? newRequestId(),
        sessionId: input.sessionId,
        memberId: input.memberId,
      },
      UnblockMemberResponseSchema,
    );
  }

  /**
   * Page events after a cursor. `nextCursor` is the cursor to pass next;
   * `hasMore` says another page follows. When the cursor has fallen out of
   * the retained log the server answers with a `resetSnapshot` instead of
   * events: replace local state with it and resume from its cursor.
   * Pass `signal` to cancel the in-flight read; the fetch rejects with an
   * abort error.
   */
  readEvents(
    sessionId: string,
    options: { afterCursor?: bigint; limit?: number; signal?: AbortSignal | undefined } = {},
  ): Promise<ReadEventsResponse> {
    return this.call(
      'ReadEvents',
      ReadEventsRequestSchema,
      {
        sessionId,
        afterCursor: options.afterCursor ?? 0n,
        limit: options.limit ?? 100,
      },
      ReadEventsResponseSchema,
      options.signal,
    );
  }

  /**
   * Poll ReadEvents forever (or until `signal` aborts or `onEvent` returns
   * false), invoking `onEvent` for each new event in cursor order.
   * Resolves with the last cursor seen, so a caller can resume with
   * `afterCursor` after a restart instead of replaying from zero.
   * Aborting cancels the in-flight read or polling delay and stops
   * delivering events, resolving with the last delivered cursor.
   * A reset snapshot requires `onReset`. Polling rejects if a reset
   * arrives without this callback, or if a request fails for another reason.
   */
  async pollEvents(sessionId: string, options: PollOptions): Promise<bigint> {
    let cursor = options.afterCursor ?? 0n;
    const intervalMs = options.intervalMs ?? 500;
    const signal = options.signal;
    for (;;) {
      if (signal?.aborted) {
        return cursor;
      }
      let page: ReadEventsResponse;
      try {
        page = await this.readEvents(sessionId, { afterCursor: cursor, signal });
      } catch (error) {
        if (isCancellation(error, signal)) {
          return cursor;
        }
        throw error;
      }
      if (signal?.aborted) {
        return cursor;
      }
      if (page.resetSnapshot !== undefined) {
        if (options.onReset === undefined) {
          throw new Error('pollEvents received a reset snapshot without an onReset callback');
        }
        await options.onReset(page.resetSnapshot);
      }
      for (const event of page.events) {
        if (options.onEvent(event) === false || signal?.aborted) {
          return event.cursor;
        }
      }
      cursor = page.nextCursor;
      if (page.hasMore) {
        continue;
      }
      if (signal?.aborted) {
        return cursor;
      }
      await new Promise<void>((resolve) => {
        const finish = () => {
          clearTimeout(timer);
          signal?.removeEventListener('abort', finish);
          resolve();
        };
        const timer = setTimeout(finish, intervalMs);
        signal?.addEventListener('abort', finish);
      });
    }
  }
}
