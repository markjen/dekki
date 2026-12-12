// End-to-end suite against a deployed Dekki table service (#191).
//
// Steps, in gate order:
//
// 1. health — GET /health and /readyz. (Not /healthz: Cloud Run's
//    frontend reserves that path and answers its own 404 before the
//    request reaches the container — verified Dec 5 2026 against the
//    staging service, where /healthz 404s with no x-dekki-revision
//    header while /health, /readyz and even /healthz/ reach the
//    service. /readyz is the stronger check anyway: it proves the
//    store answers and the verifier keys loaded.)
// 2. catalog-binary — GetRuleCatalog over binary protobuf via the #181 Node client.
// 3. catalog-protojson — the same call over ProtoJSON; the two must decode identically.
// 4. auth-anonymous — four test principals sign in through the normal flow
//    (test tokens locally, anonymous Identity Platform sign-in on staging, #173).
// 5. create-table — the owner creates an `e2e-` table.
// 6. join-by-invite — three guests resolve the invite and join (#60).
// 7. seat-and-ready — select Hearts and seat all four members (#218).
// 8. select-game-start-hand — start the Hearts hand.
// 9. play-hand-hearts — four bots play and settle one Hearts hand.
// 10. play-hand-euchre — select Euchre, seat all four, and play and settle
//     one Euchre hand.
// 11. play-hand-bigtwo — select Big Two, seat all four, and play and settle
//     one Big Two hand.
// 12. play-hand-holdem — select Texas Hold'em, seat all four, and play and
//     settle one Hold'em hand (bots only check or call, to a showdown).
// 13. cursor-resume — a fresh client resumes from the head cursor without replay.
//
// Steps 6–12 grow with their features (#191: "add each step as its feature
// lands"). Until a step's feature is served, the step records SKIP with the
// blocking issue instead of failing the gate. A step that is served and
// misbehaves FAILS, and a failed run blocks promotion.
//
// Data hygiene: every table title and display name carries the `e2e-<runId>`
// prefix, and cleanup archives the table at the end. Staging data from real
// testers is never touched.
//
// Usage:
//   DEKKI_E2E_URL=http://127.0.0.1:8080 npm run run          # local, test auth
//   DEKKI_E2E_URL=https://<staging> DEKKI_E2E_AUTH=identity-platform \
//     DEKKI_E2E_IDENTITY_API_KEY=<key> npm run run           # staging
import { create, fromJsonString, toBinary } from '@bufbuild/protobuf';
import {
  AdjustKind,
  DekkiClient,
  DekkiError,
  Rank,
  Suit,
  bigTwoRules,
  chooseBigTwoPlay,
  chooseEuchreCard,
  chooseEuchreDiscard,
  chooseHeartsCard,
  chooseHoldemAction,
  chooseTrumpSuit,
  euchreRules,
  heartsRules,
  holdemRules,
  shouldOrderUp,
  type Card,
  type GameRules,
} from '../../../clients/ts/src/index';
import { CardListSchema, EmptySchema, Phase } from '../../../clients/ts/src/gen/dekki/card/v1/common_pb';
import { TurnCommandSchema } from '../../../clients/ts/src/gen/dekki/card/v1/commands_pb';
import {
  BigTwoCommandSchema,
  type BigTwoCommand,
} from '../../../clients/ts/src/gen/dekki/card/v1/big_two_pb';
import {
  EuchreCommandSchema,
  TrumpChoiceSchema,
  type EuchreCommand,
} from '../../../clients/ts/src/gen/dekki/card/v1/euchre_pb';
import { HeartsCommandSchema } from '../../../clients/ts/src/gen/dekki/card/v1/hearts_pb';
import {
  HoldEmCommandSchema,
  type HoldEmCommand,
} from '../../../clients/ts/src/gen/dekki/card/v1/holdem_pb';
import { GetRuleCatalogResponseSchema } from '../../../clients/ts/src/gen/dekki/card/v1/table_pb';
import type { SessionView } from '../../../clients/ts/src/gen/dekki/card/v1/table_pb';
import type { EventView } from '../../../clients/ts/src/gen/dekki/card/v1/history_pb';
import { signInAnonymous, testPrincipalToken, type TestPrincipal } from './auth';
import { loadConfig, validateConfig } from './config';
import { ProbeHttpError, retryTransient, StepLedger, withOneRetry } from './report';
import { fetchForRevision } from './revision';

const GAME_HEARTS = 'hearts';
const GAME_EUCHRE = 'euchre';
const GAME_BIG_TWO = 'bigtwo';
const GAME_HOLDEM = 'holdem';
const MAX_HAND_ACTIONS = 60;
// A Big Two hand deals 13 cards to each of four players: at most 52
// plays, and at most three passes per trick before the lead resets, so
// the loop cap has to sit well above the 60 actions a Hearts or Euchre
// hand needs.
const MAX_BIG_TWO_ACTIONS = 240;

function isUnimplemented(error: unknown): error is DekkiError {
  return error instanceof DekkiError && error.code === 'unimplemented';
}

function describe(error: unknown): string {
  if (error instanceof DekkiError) {
    return `${error.code} (HTTP ${error.httpStatus}): ${error.message}`;
  }
  return String(error);
}

/**
 * Transient failures absorbed by a per-call retry (#745), reported at
 * the end of the run so a blip that passed is still visible.
 */
let transientRetries = 0;

function transient<T>(fn: () => Promise<T>): Promise<T> {
  return retryTransient(fn, {
    onRetry: (error) => {
      transientRetries++;
      console.log(`Transient failure, retrying: ${describe(error)}`);
    },
  });
}

/** Fresh authorized view of the table, for optimistic-concurrency versions. */
async function freshView(client: DekkiClient, sessionId: string): Promise<SessionView> {
  const view = await transient(() => client.getSession(sessionId));
  if (!view.session) {
    throw new Error(`GetSession ${sessionId} returned no session`);
  }
  return view.session;
}

/**
 * Read every event from `afterCursor` to the head, following `hasMore`
 * pages. One ReadEvents page holds at most 100 events (the client
 * default), and the two-hand suite now logs more than that, so a single
 * page's `nextCursor` is a page boundary, not the head.
 */
async function readAllEvents(
  client: DekkiClient,
  sessionId: string,
  afterCursor: bigint,
): Promise<{ events: EventView[]; nextCursor: bigint }> {
  const events: EventView[] = [];
  let cursor = afterCursor;
  for (let pages = 0; pages < 100; pages++) {
    const page = await transient(() => client.readEvents(sessionId, { afterCursor: cursor }));
    events.push(...page.events);
    cursor = page.nextCursor;
    if (!page.hasMore) {
      return { events, nextCursor: cursor };
    }
  }
  throw new Error('readAllEvents: event log did not end within 100 pages');
}

async function apply(
  client: DekkiClient,
  sessionId: string,
  command: Parameters<DekkiClient['applyCommand']>[0]['command'],
): Promise<bigint> {
  const session = await freshView(client, sessionId);
  // One request ID for every attempt: a retry after a commit replays it.
  const request = {
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: session.stateVersion,
    authorityEpoch: session.authorityEpoch,
    expectedTurnToken: 0n,
    command,
  };
  const response = await transient(() => client.applyCommand(request));
  return response.committedStateVersion;
}

/**
 * Select `rules` for the table, then seat and ready every member in
 * `members` (seat order follows map order). Selecting a game resets
 * seats and readiness, so this runs after every select.
 */
async function seatAndReady(
  ownerClient: DekkiClient,
  sessionId: string,
  rules: GameRules,
  members: Map<string, DekkiClient>,
): Promise<void> {
  await apply(ownerClient, sessionId, { case: 'selectGame', value: rules });
  const view = await freshView(ownerClient, sessionId);
  let seatNumber = 0;
  for (const [memberId, client] of members) {
    seatNumber++;
    if (view.members.find((member) => member.memberId === memberId)?.seatNumber !== seatNumber) {
      await apply(ownerClient, sessionId, {
        case: 'setSeat',
        value: { memberId, seatNumber },
      });
    }
    await apply(client, sessionId, { case: 'setReady', value: { ready: true } });
  }
}

async function main(): Promise<number> {
  const config = loadConfig();
  const ledger = new StepLedger(config.runId, config.url, config.imageDigest);
  const prefix = `e2e-${config.runId}`;
  let sessionId = '';
  let owner: TestPrincipal | undefined;
  let ownerClient: DekkiClient | undefined;
  const guests: { role: string; client: DekkiClient }[] = [];
  const joinedClients = new Map<string, DekkiClient>();
  let handStarted = false;

  try {
    validateConfig(config);
    const stagingFetch = fetchForRevision(process.env.DEKKI_E2E_REVISION);

    // 1. Health -----------------------------------------------------------------
    ledger.start('health');
    try {
      const { retried } = await withOneRetry(async () => {
        // /healthz is NOT checked here: Cloud Run's frontend
        // reserves it and answers its own 404 before the request
        // reaches the container (see the step-1 comment above).
        for (const path of ['/health', '/readyz']) {
          const response = await stagingFetch(`${config.url}${path}`);
          if (!response.ok) {
            throw new ProbeHttpError(`GET ${path}`, response.status);
          }
          const body = (await response.json()) as { status?: string };
          if (body.status !== 'ok') {
            throw new Error(`GET ${path} answered ${JSON.stringify(body)}`);
          }
        }
      }, true);
      ledger.pass('GET /health and /readyz both answer {"status":"ok"}', { retried });
    } catch (error) {
      ledger.fail(`health check failed: ${describe(error)}`);
    }

    // 2. Catalog over binary protobuf -------------------------------------------
    let binaryCatalog: Uint8Array | undefined;
    ledger.start('catalog-binary');
    try {
      const probe = new DekkiClient(config.url, { fetch: stagingFetch });
      const { value: catalog, retried } = await withOneRetry(
        () => probe.getRuleCatalog(),
        true,
      );
      if (catalog.options.length === 0) {
        throw new Error('catalog is empty');
      }
      binaryCatalog = toBinary(GetRuleCatalogResponseSchema, catalog);
      ledger.pass(
        `${catalog.options.length} catalog option(s) over binary protobuf`,
        { retried },
      );
    } catch (error) {
      ledger.fail(`binary catalog call failed: ${describe(error)}`);
    }

    // 3. Catalog over ProtoJSON --------------------------------------------------
    ledger.start('catalog-protojson');
    try {
      if (!binaryCatalog) {
        ledger.skip('binary catalog step failed, nothing to compare against', 'catalog-binary');
      } else {
        const { value: body, retried } = await withOneRetry(async () => {
          const response = await stagingFetch(
            `${config.url}/dekki.card.v1.CardTableService/GetRuleCatalog`,
            {
              method: 'POST',
              headers: {
                'Content-Type': 'application/json',
                'Connect-Protocol-Version': '1',
              },
              body: '{}',
            },
          );
          if (response.status !== 200) {
            throw new ProbeHttpError('ProtoJSON catalog call', response.status);
          }
          return response.text();
        }, true);
        const decoded = fromJsonString(GetRuleCatalogResponseSchema, body);
        const jsonBytes = toBinary(GetRuleCatalogResponseSchema, decoded);
        if (
          jsonBytes.length !== binaryCatalog.length ||
          !jsonBytes.every((byte, i) => byte === binaryCatalog![i])
        ) {
          throw new Error('ProtoJSON catalog response differs from the binary response');
        }
        ledger.pass('ProtoJSON catalog decodes identically to the binary response', { retried });
      }
    } catch (error) {
      ledger.fail(`ProtoJSON catalog call failed: ${describe(error)}`);
    }

    // 4. Anonymous sign-in ------------------------------------------------------
    ledger.start('auth-anonymous');
    try {
      const signIn = async (role: string): Promise<TestPrincipal> =>
        config.authMode === 'test'
          ? testPrincipalToken(config.runId, role)
          : signInAnonymous(config.identityApiKey!, config.identityBaseUrl);
      const signedInOwner = await signIn('owner');
      for (const role of ['guest-1', 'guest-2', 'guest-3']) {
        const principal = await signIn(role);
        guests.push({
          role,
          client: new DekkiClient(config.url, { token: principal.token, fetch: stagingFetch }),
        });
      }
      owner = signedInOwner;
      ownerClient = new DekkiClient(config.url, { token: owner.token, fetch: stagingFetch });
      ledger.pass(`four principals signed in via ${config.authMode}`);
    } catch (error) {
      ledger.fail(`sign-in failed: ${describe(error)}`);
    }

    // 5. Create a table ----------------------------------------------------------
    let joinCode = '';
    ledger.start('create-table');
    try {
      if (!ownerClient) {
        ledger.skip('no signed-in owner', 'auth-anonymous');
      } else {
        const created = await ownerClient.createSession({
          title: prefix,
          displayName: `${prefix}-owner`,
        });
        if (!created.session) {
          throw new Error('CreateSession returned no session');
        }
        sessionId = created.session.sessionId;
        joinedClients.set(created.session.viewerMemberId, ownerClient);
        joinCode = created.joinCode;
        ledger.pass(
          `created table ${sessionId}${joinCode ? ` with join code` : ' (no join code issued yet)'}`,
        );
      }
    } catch (error) {
      ledger.fail(`create table failed: ${describe(error)}`);
    }

    // 6. Join by invite ----------------------------------------------------------
    let joined = false;
    ledger.start('join-by-invite');
    try {
      if (!sessionId) {
        ledger.skip('no table to join', 'create-table');
      } else if (joinCode === '') {
        ledger.skip('CreateSession issued no join code', '#60 invites');
      } else {
        for (const { role, client } of guests) {
          const resolved = await client.resolveInvite(joinCode);
          if (resolved.title !== prefix) {
            throw new Error(`ResolveInvite answered title ${JSON.stringify(resolved.title)}`);
          }
          const response = await client.joinSession({ joinCode, displayName: `${prefix}-${role}` });
          const memberId = response.session?.viewerMemberId;
          if (!memberId || response.session?.sessionId !== sessionId || joinedClients.has(memberId)) {
            throw new Error(`JoinSession did not return a new member for ${role}`);
          }
          joinedClients.set(memberId, client);
        }
        joined = true;
        ledger.pass('three guests joined by invite');
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`join is not served yet: ${describe(error)}`, '#73 invites slice');
      } else {
        ledger.fail(`join by invite failed: ${describe(error)}`);
      }
    }

    // 7. Select Hearts before seating: selecting a game resets seats and readiness.
    let seated = false;
    ledger.start('seat-and-ready');
    try {
      if (!joined || !ownerClient) {
        ledger.skip('needs three joined guests', 'join-by-invite');
      } else {
        await seatAndReady(ownerClient, sessionId, heartsRules(), joinedClients);
        seated = true;
        ledger.pass('selected Hearts and seated and readied all four players');
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`seating is not served yet: ${describe(error)}`, '#218 seating slice');
      } else {
        ledger.fail(`seating failed: ${describe(error)}`);
      }
    }

    // 8. Start the Hearts hand ---------------------------------------------------
    ledger.start('select-game-start-hand');
    try {
      if (!sessionId || !ownerClient) {
        ledger.skip('no table', 'create-table');
      } else if (!seated) {
        ledger.skip('a Hearts hand needs four seated members', 'seat-and-ready');
      } else {
        await apply(ownerClient, sessionId, {
          case: 'startHand',
          value: create(EmptySchema, {}),
        });
        if (!(await freshView(ownerClient, sessionId)).activeHand?.handId) {
          throw new Error('StartHand returned without a dealt hand');
        }
        handStarted = true;
        ledger.pass('Hearts hand started');
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`hand start is not served yet: ${describe(error)}`, '#73 game-flow slice');
      } else {
        ledger.fail(`start hand failed: ${describe(error)}`);
      }
    }

    // 9. Play one scripted Hearts hand ---------------------------------------------
    ledger.start('play-hand-hearts');
    try {
      if (!handStarted || !ownerClient) {
        ledger.skip('no hand in progress', 'select-game-start-hand');
      } else {
        let actions = 0;
        let complete = false;
        for (let step = 0; step < MAX_HAND_ACTIONS; step++) {
          const ownerView = await freshView(ownerClient, sessionId);
          const hand = ownerView.activeHand;
          if (!hand?.handId) {
            throw new Error('the active hand disappeared before settlement');
          }
          if (!hand.actingMemberId) {
            complete = true;
            break;
          }
          const actorClient = joinedClients.get(hand.actingMemberId);
          if (!actorClient) throw new Error('the acting member is not one of the four players');
          const actorView =
            actorClient === ownerClient
              ? ownerView
              : await freshView(actorClient, sessionId);
          const actorHand = actorView.activeHand;
          if (!actorHand || actorHand.actingMemberId !== actorView.viewerMemberId) {
            throw new Error('no bot is the acting member, but a hand is active');
          }
          const play = actorHand.legalActions.find(
            (action) => action.action.case === 'playCards',
          );
          const pass = actorHand.legalActions.find(
            (action) => action.action.case === 'passCards',
          );
          if (play?.action.case === 'playCards') {
            const eligible = play.action.value.eligibleCards;
            const own = actorHand.ownCards.filter((card) =>
              eligible.some(
                (e) => e.rank === card.rank && e.suit === card.suit,
              ),
            );
            const pool = own.length > 0 ? own : eligible;
            const pick = chooseHeartsCard(pool);
            await submitHearts(actorClient, sessionId, actorHand.handId, {
              case: 'playCard',
              value: pick,
            });
            actions += 1;
          } else if (pass?.action.case === 'passCards') {
            const eligible = pass.action.value.eligibleCards;
            const count = Math.max(1, pass.action.value.minCards);
            const picked = [...eligible]
              .sort((a, b) => heartsPointsOf(b) - heartsPointsOf(a))
              .slice(0, count);
            await submitHearts(actorClient, sessionId, actorHand.handId, {
              case: 'passCards',
              value: create(CardListSchema, { cards: picked }),
            });
            actions += 1;
          } else {
            throw new Error(
              `acting member has no play/pass legal action (saw ${actorHand.legalActions.map((a) => a.action.case).join(', ') || 'none'})`,
            );
          }
        }
        if (!complete) {
          throw new Error(`hand did not complete within ${MAX_HAND_ACTIONS} actions`);
        }
        if (actions !== 56) {
          throw new Error(`expected 4 passes and 52 plays, got ${actions} actions`);
        }
        await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        const settled = await freshView(ownerClient, sessionId);
        if (!settled.gameScores.some((score) => score.points !== 0n)) {
          throw new Error('settled Hearts hand returned no points');
        }
        ledger.pass(`played and settled one scripted ${GAME_HEARTS} hand (${actions} actions)`);
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`card play is not served yet: ${describe(error)}`, '#73 game-flow slice');
      } else {
        ledger.fail(`scripted Hearts hand failed: ${describe(error)}`);
      }
    }

    // 10. Play one scripted Euchre hand ------------------------------------------
    // Selecting Euchre starts a new game run, which resets seats and
    // readiness, so this step re-seats and re-readies, starts the hand,
    // and plays it out. The bots never go alone (the view never offers
    // it), so a hand is 5 tricks of 4 plays; the bidding, the dealer
    // discard and the decline-alone pass add 3 to 11 actions on top.
    ledger.start('play-hand-euchre');
    try {
      if (!sessionId || !ownerClient) {
        ledger.skip('no table', 'create-table');
      } else if (!joined) {
        ledger.skip('needs three joined guests', 'join-by-invite');
      } else {
        // A Hearts step that failed mid-hand leaves its hand in play, and
        // selecting a game is only allowed between hands: end it first
        // so this step reports on Euchre, not on the Hearts failure (#745).
        // The phase decides, not `activeHand`, which still shows a
        // settled hand between hands.
        if ((await freshView(ownerClient, sessionId)).phase === Phase.PLAYING) {
          await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        }
        await seatAndReady(ownerClient, sessionId, euchreRules(), joinedClients);
        await apply(ownerClient, sessionId, {
          case: 'startHand',
          value: create(EmptySchema, {}),
        });
        if (!(await freshView(ownerClient, sessionId)).activeHand?.handId) {
          throw new Error('StartHand returned without a dealt Euchre hand');
        }
        // Trump once named is public state; the hand view does not
        // carry it, so the step tracks it from the bots' own bids and
        // hands it to the discard/play chooser.
        let trump: Suit | undefined;
        let actions = 0;
        let plays = 0;
        let bids = 0;
        let complete = false;
        let stage = '';
        for (let step = 0; step < MAX_HAND_ACTIONS; step++) {
          const ownerView = await freshView(ownerClient, sessionId);
          const hand = ownerView.activeHand;
          if (!hand?.handId) {
            throw new Error('the active hand disappeared before settlement');
          }
          stage = hand.stage;
          if (!hand.actingMemberId) {
            complete = true;
            break;
          }
          const actorClient = joinedClients.get(hand.actingMemberId);
          if (!actorClient) throw new Error('the acting member is not one of the four players');
          const actorView =
            actorClient === ownerClient
              ? ownerView
              : await freshView(actorClient, sessionId);
          const actorHand = actorView.activeHand;
          if (!actorHand || actorHand.actingMemberId !== actorView.viewerMemberId) {
            throw new Error('no bot is the acting member, but a hand is active');
          }
          const chooseTrump = actorHand.legalActions.find(
            (action) => action.action.case === 'chooseTrump',
          );
          const discard = actorHand.legalActions.find(
            (action) => action.action.case === 'discard',
          );
          const play = actorHand.legalActions.find(
            (action) => action.action.case === 'playCards',
          );
          const pass = actorHand.legalActions.find(
            (action) => action.action.case === 'passTurn',
          );
          if (chooseTrump?.action.case === 'chooseTrump') {
            const options = chooseTrump.action.value;
            if (actorHand.stage === 'bid-round-one') {
              const upcardSuit =
                actorHand.board[0]?.suit ?? options.eligibleSuits[0]!;
              if (shouldOrderUp(actorHand.ownCards, upcardSuit)) {
                await submitEuchre(actorClient, sessionId, actorHand.handId, {
                  case: 'orderUp',
                  value: create(EmptySchema, {}),
                });
                trump = upcardSuit;
                bids += 1;
              } else {
                await submitEuchre(actorClient, sessionId, actorHand.handId, {
                  case: 'pass',
                  value: create(EmptySchema, {}),
                });
              }
            } else {
              // Bid round two: name trump, or pass unless the dealer is
              // forced to name it (stick-the-dealer: no pass offered).
              const forced = !pass;
              const named = chooseTrumpSuit(
                actorHand.ownCards,
                options.eligibleSuits,
                forced,
              );
              if (named !== undefined) {
                await submitEuchre(actorClient, sessionId, actorHand.handId, {
                  case: 'nameTrump',
                  value: create(TrumpChoiceSchema, { suit: named }),
                });
                trump = named;
                bids += 1;
              } else {
                await submitEuchre(actorClient, sessionId, actorHand.handId, {
                  case: 'pass',
                  value: create(EmptySchema, {}),
                });
              }
            }
            actions += 1;
          } else if (discard?.action.case === 'discard') {
            const pick = chooseEuchreDiscard(discard.action.value.eligibleCards, trump);
            await submitEuchre(actorClient, sessionId, actorHand.handId, {
              case: 'discard',
              value: pick,
            });
            actions += 1;
          } else if (play?.action.case === 'playCards') {
            const pick = chooseEuchreCard(play.action.value.eligibleCards, trump);
            await submitEuchre(actorClient, sessionId, actorHand.handId, {
              case: 'playCard',
              value: pick,
            });
            actions += 1;
            plays += 1;
          } else if (pass) {
            // Declare-alone: the view never offers go-alone, so passing
            // declines it.
            await submitEuchre(actorClient, sessionId, actorHand.handId, {
              case: 'pass',
              value: create(EmptySchema, {}),
            });
            actions += 1;
          } else {
            throw new Error(
              `acting member has no Euchre legal action (saw ${actorHand.legalActions.map((a) => a.action.case).join(', ') || 'none'})`,
            );
          }
        }
        if (!complete) {
          throw new Error(`Euchre hand did not complete within ${MAX_HAND_ACTIONS} actions`);
        }
        if (stage !== 'complete') {
          throw new Error(`Euchre hand ended at stage ${JSON.stringify(stage)}, not 'complete'`);
        }
        if (plays !== 20) {
          throw new Error(`expected 5 tricks of 4 plays, got ${plays} plays`);
        }
        if (actions < 23 || actions > 31) {
          throw new Error(`expected 23-31 Euchre actions, got ${actions}`);
        }
        if (bids === 0) {
          throw new Error('no trump was ever named in the Euchre hand');
        }
        await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        const settled = await freshView(ownerClient, sessionId);
        if (!settled.gameScores.some((score) => score.points !== 0n)) {
          throw new Error('settled Euchre hand returned no points');
        }
        ledger.pass(`played and settled one scripted ${GAME_EUCHRE} hand (${actions} actions, ${plays} plays)`);
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`Euchre play is not served yet: ${describe(error)}`, '#78 euchre slice');
      } else {
        ledger.fail(`scripted Euchre hand failed: ${describe(error)}`);
      }
    }

    // 11. Play one scripted Big Two hand --------------------------------------------
    // Select Big Two, seat all four, and play it out. The bots play the
    // lowest legal combination that beats the table (or the lowest legal
    // combination on a fresh lead, which contains the 3 of diamonds when
    // held — hand 1's opening card) and pass when nothing beats it. A
    // hand ends once three players have emptied their hands; the winner
    // is credited one run point at EndHand, as for the other games.
    ledger.start('play-hand-bigtwo');
    try {
      if (!sessionId || !ownerClient) {
        ledger.skip('no table', 'create-table');
      } else if (!joined) {
        ledger.skip('needs three joined guests', 'join-by-invite');
      } else {
        // As in the Euchre step: a prior step that failed mid-hand leaves
        // its hand in play, and selecting a game is only allowed between
        // hands, so end it first (#745).
        if ((await freshView(ownerClient, sessionId)).phase === Phase.PLAYING) {
          await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        }
        await seatAndReady(ownerClient, sessionId, bigTwoRules(), joinedClients);
        await apply(ownerClient, sessionId, {
          case: 'startHand',
          value: create(EmptySchema, {}),
        });
        if (!(await freshView(ownerClient, sessionId)).activeHand?.handId) {
          throw new Error('StartHand returned without a dealt Big Two hand');
        }
        let actions = 0;
        let plays = 0;
        let passes = 0;
        let complete = false;
        let stage = '';
        for (let step = 0; step < MAX_BIG_TWO_ACTIONS; step++) {
          const ownerView = await freshView(ownerClient, sessionId);
          const hand = ownerView.activeHand;
          if (!hand?.handId) {
            throw new Error('the active hand disappeared before settlement');
          }
          stage = hand.stage;
          if (!hand.actingMemberId) {
            complete = true;
            break;
          }
          const actorClient = joinedClients.get(hand.actingMemberId);
          if (!actorClient) throw new Error('the acting member is not one of the four players');
          const actorView =
            actorClient === ownerClient
              ? ownerView
              : await freshView(actorClient, sessionId);
          const actorHand = actorView.activeHand;
          if (!actorHand || actorHand.actingMemberId !== actorView.viewerMemberId) {
            throw new Error('no bot is the acting member, but a hand is active');
          }
          const play = actorHand.legalActions.find(
            (action) => action.action.case === 'playCards',
          );
          const pass = actorHand.legalActions.find(
            (action) => action.action.case === 'passTurn',
          );
          const currentPlay = actorHand.currentPlay[0]?.cards ?? [];
          const pick = chooseBigTwoPlay(actorHand.ownCards, currentPlay);
          if (pick !== undefined) {
            if (!play) {
              throw new Error('bot has a legal play but the view offers no playCards action');
            }
            await submitBigTwo(actorClient, sessionId, actorHand.handId, {
              case: 'playCards',
              value: create(CardListSchema, { cards: pick.cards }),
            });
            actions += 1;
            plays += 1;
          } else if (pass) {
            await submitBigTwo(actorClient, sessionId, actorHand.handId, {
              case: 'passTurn',
              value: create(EmptySchema, {}),
            });
            actions += 1;
            passes += 1;
          } else {
            throw new Error(
              `acting member has no Big Two legal action (saw ${actorHand.legalActions.map((a) => a.action.case).join(', ') || 'none'})`,
            );
          }
        }
        if (!complete) {
          throw new Error(
            `Big Two hand did not complete within ${MAX_BIG_TWO_ACTIONS} actions`,
          );
        }
        if (stage !== 'complete') {
          throw new Error(`Big Two hand ended at stage ${JSON.stringify(stage)}, not 'complete'`);
        }
        if (plays === 0) {
          throw new Error('Big Two hand completed without a single play');
        }
        await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        const settled = await freshView(ownerClient, sessionId);
        if (!settled.gameScores.some((score) => score.points !== 0n)) {
          throw new Error('settled Big Two hand returned no points');
        }
        ledger.pass(
          `played and settled one scripted ${GAME_BIG_TWO} hand (${actions} actions, ${plays} plays, ${passes} passes)`,
        );
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`Big Two play is not served yet: ${describe(error)}`, '#77 big-two slice');
      } else {
        ledger.fail(`scripted Big Two hand failed: ${describe(error)}`);
      }
    }

    // 12. Play one scripted Hold'em hand --------------------------------------------
    // Select Hold'em, seat all four, and play it out. The bots only
    // check or call (never wager or fold), deciding from the acting
    // seat's own legal actions alone, so with 1/2 blinds every bot
    // stays in through all four streets to a showdown: 4 preflop
    // actions (three calls and the big blind's check) and 4 checks on
    // each later street, 16 actions in all, and a pot of at least the
    // 8 chips the four players put in preflop.
    ledger.start('play-hand-holdem');
    try {
      if (!sessionId || !ownerClient) {
        ledger.skip('no table', 'create-table');
      } else if (!joined) {
        ledger.skip('needs three joined guests', 'join-by-invite');
      } else {
        // As in the Euchre step: a prior step that failed mid-hand leaves
        // its hand in play, and selecting a game is only allowed between
        // hands, so end it first (#745).
        if ((await freshView(ownerClient, sessionId)).phase === Phase.PLAYING) {
          await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        }
        await seatAndReady(ownerClient, sessionId, holdemRules(), joinedClients);
        // A Hold'em hand deals the ledger's stacks, so the owner first
        // grants each player the 100-chip starting stack (leader-only,
        // between hands) — without chips StartHand refuses.
        for (const memberId of joinedClients.keys()) {
          await apply(ownerClient, sessionId, {
            case: 'adjustStack',
            value: {
              memberId,
              delta: 100n,
              reason: 'e2e holdem starting stack',
              kind: AdjustKind.GRANT,
            },
          });
        }
        await apply(ownerClient, sessionId, {
          case: 'startHand',
          value: create(EmptySchema, {}),
        });
        if (!(await freshView(ownerClient, sessionId)).activeHand?.handId) {
          throw new Error('StartHand returned without a dealt Hold\'em hand');
        }
        let actions = 0;
        let checks = 0;
        let calls = 0;
        let complete = false;
        let stage = '';
        let boardCards = 0;
        let potTotal = 0n;
        let potWinners = 0;
        for (let step = 0; step < MAX_HAND_ACTIONS; step++) {
          const ownerView = await freshView(ownerClient, sessionId);
          const hand = ownerView.activeHand;
          if (!hand?.handId) {
            throw new Error('the active hand disappeared before settlement');
          }
          stage = hand.stage;
          boardCards = hand.board.length;
          potTotal = hand.pots.reduce((sum, pot) => sum + pot.amount, 0n);
          potWinners = hand.pots.reduce(
            (count, pot) => count + pot.winnerMemberIds.length,
            0,
          );
          if (!hand.actingMemberId) {
            complete = true;
            break;
          }
          const actorClient = joinedClients.get(hand.actingMemberId);
          if (!actorClient) throw new Error('the acting member is not one of the four players');
          const actorView =
            actorClient === ownerClient
              ? ownerView
              : await freshView(actorClient, sessionId);
          const actorHand = actorView.activeHand;
          if (!actorHand || actorHand.actingMemberId !== actorView.viewerMemberId) {
            throw new Error('no bot is the acting member, but a hand is active');
          }
          if (actorHand.ownCards.length !== 2) {
            throw new Error(
              `acting member holds ${actorHand.ownCards.length} hole cards, expected 2`,
            );
          }
          const cases = actorHand.legalActions.flatMap((action) =>
            action.action.case ? [action.action.case] : [],
          );
          const pick = chooseHoldemAction(cases);
          if (pick === undefined) {
            throw new Error(
              `acting member can neither check nor call (saw ${cases.join(', ') || 'none'})`,
            );
          }
          await submitHoldem(actorClient, sessionId, actorHand.handId, {
            case: pick,
            value: create(EmptySchema, {}),
          });
          actions += 1;
          if (pick === 'check') {
            checks += 1;
          } else {
            calls += 1;
          }
        }
        if (!complete) {
          throw new Error(`Hold'em hand did not complete within ${MAX_HAND_ACTIONS} actions`);
        }
        if (stage !== 'complete') {
          throw new Error(`Hold'em hand ended at stage ${JSON.stringify(stage)}, not 'complete'`);
        }
        if (boardCards !== 5) {
          throw new Error(`Hold'em showdown board has ${boardCards} cards, expected 5`);
        }
        if (potWinners === 0 || potTotal < 8n) {
          throw new Error(
            `settled Hold'em pots total ${potTotal} chips with ${potWinners} winner(s), expected at least 8 chips and a winner`,
          );
        }
        await apply(ownerClient, sessionId, { case: 'endHand', value: create(EmptySchema, {}) });
        ledger.pass(
          `played and settled one scripted ${GAME_HOLDEM} hand (${actions} actions, ${checks} checks, ${calls} calls, pot ${potTotal} chips)`,
        );
      }
    } catch (error) {
      if (isUnimplemented(error)) {
        ledger.skip(`Hold'em play is not served yet: ${describe(error)}`, '#79 holdem slice');
      } else {
        ledger.fail(`scripted Hold'em hand failed: ${describe(error)}`);
      }
    }

    // 13. Restart / reconnect resume from the cursor --------------------------------
    ledger.start('cursor-resume');
    try {
      if (!sessionId || !ownerClient) {
        ledger.skip('no table', 'create-table');
      } else {
        // Table creation alone emits no event, so the log can be empty even
        // on a healthy table. Selecting a game emits `gameSelected` and is
        // served on current main, so seed the log with it when needed.
        // Reads page to the head: one page is 100 events and the suite
        // now logs more than that.
        let first = await readAllEvents(ownerClient, sessionId, 0n);
        let seeded = first.events.length > 0;
        // True when the seed's selectGame was unserved and the step was
        // already recorded as skipped below; the else after `if (seeded)`
        // must not record a second outcome for the step then.
        let seedSkipped = false;
        if (!seeded) {
          try {
            await apply(ownerClient, sessionId, {
              case: 'selectGame',
              value: heartsRules(),
            });
            first = await readAllEvents(ownerClient, sessionId, 0n);
            seeded = first.events.length > 0;
          } catch (error) {
            if (isUnimplemented(error)) {
              ledger.skip(
                `no event to resume from: ${describe(error)}`,
                '#73 game-flow slice',
              );
              seedSkipped = true;
            } else {
              throw error;
            }
          }
        }
        if (seeded) {
          const head = first.nextCursor;
          // A fresh client instance, as after a restart, resumes from the head.
          const resumed = new DekkiClient(config.url, { token: owner!.token, fetch: stagingFetch });
          const tail = await resumed.readEvents(sessionId, { afterCursor: head });
          if (tail.events.length !== 0 || tail.nextCursor !== head) {
            throw new Error(
              `resume from head cursor replayed ${tail.events.length} event(s) (nextCursor ${tail.nextCursor}, head ${head})`,
            );
          }
          const replay = await readAllEvents(resumed, sessionId, 0n);
          if (replay.nextCursor !== head || replay.events.length === 0) {
            throw new Error('replay from cursor 0 did not reach the same head');
          }
          const kinds = first.events.map((event) => event.event.case).join(', ');
          ledger.pass(
            `fresh client resumed from head cursor ${head} without replay; events: ${kinds}`,
          );
        } else if (!seedSkipped) {
          // The selectGame seed succeeded but the log is still empty, so
          // there is nothing to resume from. Fail explicitly rather than
          // letting the run pass with this step never recorded.
          ledger.fail(
            'selectGame seed succeeded but readEvents still returned 0 events; nothing to resume from',
          );
        }
      }
    } catch (error) {
      ledger.fail(`cursor resume failed: ${describe(error)}`);
    }
  } catch (error) {
    // An unexpected throw outside a step: record it as a suite-level
    // failure (#463) rather than failing the step in progress — fail
    // would throw with no step started, masking this error and skipping
    // the report write below.
    ledger.failSuite(`suite error: ${describe(error)}`);
  } finally {
    // Cleanup (best effort, never gates the run): guests leave, the
    // owner archives the `e2e-` table so staging keeps no test residue.
    if (sessionId && ownerClient) {
      for (const client of joinedClients.values()) {
        if (client === ownerClient) continue;
        try {
          await apply(client, sessionId, {
            case: 'leaveSession',
            value: create(EmptySchema, {}),
          });
          ledger.cleanupNote('guest left the table');
        } catch (error) {
          ledger.cleanupNote(`guest leave failed (ignored): ${describe(error)}`);
        }
      }
      try {
        await apply(ownerClient, sessionId, {
          case: 'archive',
          value: create(EmptySchema, {}),
        });
        ledger.cleanupNote(`archived table ${sessionId}`);
      } catch (error) {
        ledger.cleanupNote(`archive failed (ignored): ${describe(error)}`);
      }
    }
  }

  const report = ledger.writeReport(config.reportPath);
  ledger.printSummary();
  console.log(`Report: ${config.reportPath}`);
  if (transientRetries > 0) {
    console.log(`Note: ${transientRetries} call(s) passed after a transient-failure retry.`);
  }
  if (isRetryableReport(report)) {
    console.log('Note: one or more steps passed only after the single allowed retry.');
  }
  return report.verdict === 'pass' ? 0 : 1;
}

function heartsPointsOf(card: Card): number {
  // Hearts 1, queen of spades 13 — the same valuation as the #96 bot.
  if (card.suit === Suit.HEARTS) {
    return 1;
  }
  if (card.suit === Suit.SPADES && card.rank === Rank.QUEEN) {
    return 13;
  }
  return 0;
}

function isRetryableReport(report: ReturnType<StepLedger['report']>): boolean {
  return report.steps.some((step) => step.retried);
}

async function submitHearts(
  client: DekkiClient,
  sessionId: string,
  handId: string,
  action: { case: 'playCard'; value: Card } | { case: 'passCards'; value: { cards: Card[] } },
): Promise<void> {
  const session = await freshView(client, sessionId);
  // One request ID for every attempt: a retry after a commit replays it.
  const request = {
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: session.stateVersion,
    authorityEpoch: session.authorityEpoch,
    expectedTurnToken: 0n,
    command: {
      case: 'act' as const,
      value: create(TurnCommandSchema, {
        handId,
        action: {
          case: 'hearts' as const,
          value: create(HeartsCommandSchema, { action }),
        },
      }),
    },
  };
  await transient(() => client.applyCommand(request));
}

async function submitEuchre(
  client: DekkiClient,
  sessionId: string,
  handId: string,
  action: EuchreCommand['action'],
): Promise<void> {
  const session = await freshView(client, sessionId);
  // One request ID for every attempt: a retry after a commit replays it.
  const request = {
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: session.stateVersion,
    authorityEpoch: session.authorityEpoch,
    expectedTurnToken: 0n,
    command: {
      case: 'act' as const,
      value: create(TurnCommandSchema, {
        handId,
        action: {
          case: 'euchre' as const,
          value: create(EuchreCommandSchema, { action }),
        },
      }),
    },
  };
  await transient(() => client.applyCommand(request));
}

async function submitBigTwo(
  client: DekkiClient,
  sessionId: string,
  handId: string,
  action: BigTwoCommand['action'],
): Promise<void> {
  const session = await freshView(client, sessionId);
  // One request ID for every attempt: a retry after a commit replays it.
  const request = {
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: session.stateVersion,
    authorityEpoch: session.authorityEpoch,
    expectedTurnToken: 0n,
    command: {
      case: 'act' as const,
      value: create(TurnCommandSchema, {
        handId,
        action: {
          case: 'bigTwo' as const,
          value: create(BigTwoCommandSchema, { action }),
        },
      }),
    },
  };
  await transient(() => client.applyCommand(request));
}

async function submitHoldem(
  client: DekkiClient,
  sessionId: string,
  handId: string,
  action: HoldEmCommand['action'],
): Promise<void> {
  const session = await freshView(client, sessionId);
  // One request ID for every attempt: a retry after a commit replays it.
  const request = {
    sessionId,
    requestId: globalThis.crypto.randomUUID(),
    expectedStateVersion: session.stateVersion,
    authorityEpoch: session.authorityEpoch,
    expectedTurnToken: 0n,
    command: {
      case: 'act' as const,
      value: create(TurnCommandSchema, {
        handId,
        action: {
          case: 'holdEm' as const,
          value: create(HoldEmCommandSchema, { action }),
        },
      }),
    },
  };
  await transient(() => client.applyCommand(request));
}

process.exitCode = await main();
