---
name: model-first
description: Model-first development for Dekki. Load before writing code or changing a design for anything with shared or durable state — table lifecycle, seats and membership, invites, deal and card visibility, chips, bets, pots and settlement, commands, retries, cursors, host authority, reconnect and recovery — or any rule change in a game module. Extend or write the TLA+ model in spec/ first, check it with TLC, then derive the code boundaries (atomic steps, transactions, the single writer) and the tests (transition tests, counterexample replays, a seeded random walk against a Rust reference model). Not for UI layout, copy, styling, build tooling or docs-only changes.
---

Read and follow the shared [model-first skill](../../../.agents/skills/model-first/SKILL.md). It is the source of truth for every harness.
