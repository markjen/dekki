---
name: model-first
description: Model-first development for Dekki. Load before writing code or changing a design for anything with shared or durable state — table lifecycle, seats and membership, invites, deal and card visibility, chips, bets, pots and settlement, commands, retries, cursors, host authority, reconnect and recovery — or any rule change in a game module. Extend or write the TLA+ model in spec/ first, check it with TLC, then derive the code boundaries (atomic steps, transactions, the single writer) and the tests (transition tests, counterexample replays, a seeded random walk against a Rust reference model). Not for UI layout, copy, styling, build tooling or docs-only changes.
---

# Model first

The models in [spec](../../../spec) are the design. Code follows them, and tests come from them. Change the model before the code, in the same PR.

## 0. Decide

A change needs a model when it adds or alters state that is durable or reachable by more than one actor: a player, a host, a retry, a timer, a reconnect, or a second device. It also needs one when it changes the rules a game module enforces. Examples are anything that moves chips or cards, decides who sees a card, admits a member, orders commands, or recovers after a crash.

No model is needed for rendering, layout, copy, build tooling, docs, or a pure function with no stored state. Pure functions get unit tests or a Verus proof ([architecture](../../../docs/architecture.md)). Say which case applies in the PR, for example "No model: client layout only". When unsure, model it. A small model is quick, and a race found in production is expensive.

## 1. Find or start the model

Extend the model the behavior belongs to. The model map is in [architecture](../../../docs/architecture.md). Start a new `spec/<Name>.tla` only for a separate machine, and keep it small enough to read in one sitting. Reuse shared predicates such as `LedgerCore` instead of restating them.

## 2. Write the state, then the invariants

- Variables are what the authority stores (table rows, the event log, the ledger) plus what each client believes (cursor, version, cached view). Ghost variables are fine for stating rules.
- Keep constants tiny: two or three seats, a deck of a few cards, chip counts up to three. TLC finds races at small sizes.
- Write invariants first, in the game's own words: "chips are conserved across a settled hand", "no player observes another player's hole cards before showdown", "a retried command applies once". They become test assertions.

## 3. Write the actions

- Write one action per command, event, timer or failure: player and host commands, retry, restart, disconnect, reconnect.
- Split an action at every point where another actor could interleave. A read followed by a separate write is two steps. One transaction or one compare-and-set is one step. Persist and broadcast are separate steps unless the code makes them one.
- When more than one design is possible, add a design-choice constant. Keep the configuration for the design you will build in `spec/<Name>.cfg`. Put each alternative in `spec/alternatives/<Name><Form>.cfg`. Start it with `\* CI expects: PropertyName`, listing space-separated names if any of several violations can be reported first. CI requires each alternative to report one of its listed violations.

## 4. Check with TLC

```sh
bash scripts/install-tla.sh                      # once; cloud sessions do this automatically
scripts/tlc.sh <Name>                            # the built design: must pass
scripts/tlc.sh <Name> --config spec/alternatives/<Name><Form>.cfg   # should fail as documented
```

Every counterexample against the built design is a design bug. Fix the design with an atomic step, a version check, a fence or a different rule, then rerun. Do not write code until the built design passes. A new `spec/*.cfg` needs a reviewed state budget in [ci-checks.py](../../../scripts/ci-checks.py). Record the state count and the reason for any budget change ([performance](../../../docs/development.md#performance)). GitHub Actions is the source of record for the result.

## 5. Map actions to code

Before writing code, add a table for the model to [architecture](../../../docs/architecture.md) or the PR. Each row names an action, its command or handler, and how its steps become code. An atomic action becomes one transaction or one conditional write, under the single writer the model assumes. Name the version or precondition that write checks.

## 6. Derive the tests

Add these with the engine code, before or alongside it:

- **Reference model.** A Rust port of the built design. Use one method per action that returns the expected result or refusal. Keep it small and free of I/O.
- **Transition tests.** Each action on its own, refusals included.
- **Counterexample replays.** Capture the counterexample as text with the pinned TLC:

  ```sh
  scripts/tlc.sh TableLifecycle --config spec/alternatives/TableLifecycleNoRecheck.cfg > trace.txt 2>&1
  ```

  Expect a nonzero exit. Check that `trace.txt` names the expected violated property and contains the numbered trace states. Encode those states as an engine test with a comment identifying the alternative config and the TLC state numbers. Replay them through fault injection or a pause point, and check that the replay fails without the fix.
- **Seeded random walk.** Generate action sequences, for example with proptest. Apply each one to the engine and the reference model together. Compare the stored state and check every invariant after each step. Print the seed on failure.

## 7. Build, then finish

Write code until the tests pass. If the engine and the model disagree, decide which is wrong. Then fix the code, or change the model and rerun TLC. Never loosen an invariant to get green. Update the affected [architecture](../../../docs/architecture.md), [user flows](../../../docs/user-flows.md) and protobuf examples in the same PR ([delivery](../../../docs/development.md#keeping-design-and-implementation-aligned)).

## Checklist

- [ ] The PR says whether a model is needed, and why not if it isn't.
- [ ] Invariants are written in game terms, and the model passes TLC with a reviewed state budget.
- [ ] Each alternative-form configuration names the invariant it breaks, and its counterexample is replayed in tests.
- [ ] Every action maps to its handler and atomic boundary.
- [ ] The reference model, transition tests, replays and random walk pass in CI.
