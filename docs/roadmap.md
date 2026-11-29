# Dekki MVP roadmap

This is the plan for building and releasing the Dekki MVP. GitHub Issues remains the source of truth for each task ([delivery](development.md)): this page explains how the backlog fits together so many agents can work in parallel without colliding. The tracker is [#21]. Each epic is a sub-issue of the tracker, and each task is a sub-issue of its epic.

## MVP scope

The MVP ships everything in phases 0–6 of the [architecture](architecture.md#implementation-order-and-release-gates):

- **Games:** Hearts, Texas Hold'em, Big Two and Euchre, with switching among all four on one table.
- **Ways to play:** online tables on Cloud Run, Firestore and Identity Platform; a local LAN host (desktop daemon or a phone hosting); and Android/iOS Nearby.
- **Clients:** a public web app plus App Store and Google Play releases.
- **Public API:** `dekki.card.v1` published to the Buf registry, with docs, Dart and TypeScript starter clients, and a sandbox.
- **Web presence:** a public domain hosting the game, the API and an info site (landing, how to play, privacy, terms, support, data deletion).

Out of scope, kept as later milestones per the architecture: signed import of local history into a cloud account, live authority migration between devices, push notifications, real-money anything, and localization beyond English.

## Epics

| Epic | Delivers | Phase |
| --- | --- | --- |
| [#22] Foundations, scaffolding and spikes | Rust workspace, Flutter app, proto split and codegen, Connect/HTTP, Verus and device spikes | 0 |
| [#23] Table engine core | rules-core, visibility, ledger, lifecycle, seating, command processor, game flow, timers, membership | 1 |
| [#24] Storage, service API and vertical slice | storage contract, SQLite, service, auth, invites, account linking, history, CLI, benchmarks | 1 |
| [#25] Flutter app shell and shared UI | design system, sync layer, navigation, create/join, lobby, table framework, settings, history, accounts | 1–3 |
| [#26] Hearts end to end | Hearts module and UI, full mixed-device match | 2 |
| [#27] Cloud platform, domain and private alpha | Terraform, domain and DNS, web hosting, Firestore, sign-in, deploys, timers, observability, production | 3 |
| [#28] Chips and Texas Hold'em | betting model, evaluator, module, chips, UI, release gate | 4 |
| [#29] Big Two | ruleset and model, module, UI | 5 |
| [#30] Euchre | ruleset and model, module, UI | 5 |
| [#33] Public API publication | docs, starter clients, sandbox, publishing | 5 |
| [#31] Local LAN host | authority model, daemon, pairing, embedded host, local UI, device matrix | 6 |
| [#32] Nearby play | envelope, Android and iOS plugins, device matrix | 6 |
| [#34] Launch readiness, info site and store release | legal, info site, privacy and deletion, safety, switching, a11y, security, load, store pipelines and listings, beta, launch | — |

```mermaid
flowchart LR
  F["#22 Foundations"] --> E["#23 Engine"]
  F --> A["#25 App shell"]
  F --> C["#27 Cloud"]
  E --> S["#24 Service + slice"]
  S --> H["#26 Hearts"]
  A --> H
  S --> C
  H --> C
  E --> P["#28 Hold'em"]
  E --> B["#29 Big Two"]
  E --> U["#30 Euchre"]
  S --> L["#31 LAN"]
  L --> N["#32 Nearby"]
  S --> API["#33 Public API"]
  C --> API
  P --> R["#34 Launch"]
  B --> R
  U --> R
  N --> R
  API --> R
  C --> R
```

## Start now

These tasks have no unmet dependencies. Several agents can start them in parallel today.

| Task | Notes |
| --- | --- |
| [#35] Roadmap and ownership docs | This page. |
| [#36] Rust workspace with every crate skeleton | Unblocks most Rust work. Do it first. |
| [#37] Flutter app scaffold and CI | Unblocks all app work. |
| [#38] LAN and Nearby device spike | Needs physical devices. |
| [#39] Terraform bootstrap | Needs an operator for the first apply. |
| [#53] Domain: choose and register | The name choice and purchase can start now; the Terraform part waits for [#39]. |
| [#20] Acting-leader authority model | TLA+ only. |
| [#40] Hold'em betting model and ruleset | TLA+ and rules doc. |
| [#41] Big Two ruleset and model | TLA+ and rules doc; owner decisions. |
| [#42] Euchre ruleset and model | TLA+ and rules doc; owner decisions. |
| [#43] Local authority model | TLA+ only. |
| [#44] Legal drafts | Docs; needs legal review later. |

Once [#36] lands, these open: [#45], [#46], [#47], [#48], [#49], [#50]. Once [#37] lands: [#51]. Once [#39] lands: [#52] and the DNS part of [#53].

## Task dependencies

Each row lists the issues that must land first. The issue bodies carry the same list plus related issues and the write paths each task owns.

| Task | Depends on |
| --- | --- |
| [#45] Proto split, codegen, pre-release policy | [#36] |
| [#46] Verus spike | [#36] |
| [#47] rules-core | [#36] |
| [#48] Ledger | [#36] |
| [#49] Table lifecycle | [#36] |
| [#50] Hold'em evaluator | [#36] |
| [#51] Design system | [#37] |
| [#52] App Terraform and staging | [#39] |
| [#53] Domain and Cloud DNS | [#39] (Terraform part) |
| [#54] Connect/HTTP spike | [#45], [#37] |
| [#55] Visibility and noninterference | [#47] |
| [#56] Seating and leadership | [#49] |
| [#57] Command processor | [#49] |
| [#58] Leaving and member removal | [#49] |
| [#59] Auth | [#45] |
| [#60] Invites | [#49] |
| [#61] Web hosting and app links | [#52], [#53], [#37] |
| [#62] Info site | [#53], [#44] |
| [#63] Host chip management | [#48], [#49], [#20] |
| [#64] Game run and hand flow | [#47], [#57] |
| [#65] Storage trait and contract tests | [#57] |
| [#66] Account linking | [#49], [#59] |
| [#67] Dart sync layer | [#54], [#45] |
| [#68] Navigation and Home | [#51] |
| [#69] Sign-in (Identity Platform) | [#52], [#59], [#37] |
| [#70] Retention and deletion policy | [#58] |
| [#71] Name safety, report, remove | [#58] |
| [#72] SQLite adapter | [#65] |
| [#73] Table service | [#54], [#59], [#64], [#65] |
| [#74] Firestore adapter and Cloud KMS | [#65], [#52] |
| [#75] Turn timers and away | [#57], [#64], [#56] |
| [#76] Hearts module | [#47], [#55], [#64] |
| [#77] Big Two module | [#41], [#64], [#55] |
| [#78] Euchre module | [#42], [#64], [#55] |
| [#79] Hold'em module | [#40], [#46], [#48], [#50], [#55], [#64] |
| [#80] Table screen framework | [#51], [#67] |
| [#81] Create, share, join | [#67], [#68] |
| [#82] Settings | [#68] |
| [#83] Nearby envelope | [#45], [#43] |
| [#84] Game switching model | [#56], [#49], [#20] |
| [#85] CLI | [#73] |
| [#86] History APIs | [#73], [#55] |
| [#87] Lobby UI | [#81], [#56] |
| [#88] Accounts UI | [#69], [#66], [#68] |
| [#89] Hearts UI | [#80], [#76] |
| [#90] Hold'em UI | [#80], [#79] |
| [#91] Big Two UI | [#80], [#77] |
| [#92] Euchre UI | [#80], [#78] |
| [#93] Deploy pipeline | [#52], [#73] |
| [#94] Cloud Tasks timers | [#75], [#52], [#73] |
| [#95] Local host daemon | [#72], [#73], [#43], [#59] |
| [#96] Starter clients | [#54], [#73] |
| [#97] Account deletion | [#70], [#69], [#73] |
| [#98] Vertical slice exit test | [#72], [#73], [#85], [#64], [#60] |
| [#99] History UI | [#68], [#86] |
| [#100] Host chips UI | [#63], [#87], [#86] |
| [#101] Observability | [#52], [#93] |
| [#102] Production and DR | [#52], [#93], [#53] |
| [#103] Local pairing | [#95], [#81] |
| [#104] Embedded mobile host | [#95], [#38] |
| [#105] Public API docs | [#73], [#69], [#54] |
| [#106] Sandbox | [#93], [#53], [#39] |
| [#107] iOS release pipeline | [#37], [#69] |
| [#108] Android release pipeline | [#37] |
| [#109] Benchmarks | [#98] |
| [#110] Hearts exit | [#76], [#89], [#98], [#81], [#87] |
| [#111] Local play UI | [#103], [#104], [#81] |
| [#112] Android Nearby plugin | [#83], [#104], [#38] |
| [#113] iOS Nearby plugin | [#83], [#104], [#38] |
| [#114] Hold'em release gate | [#79], [#90], [#100] |
| [#115] Accessibility audit | [#87], [#89], [#90], [#91], [#92] |
| [#116] Switch-game UI and cross-game test | [#84], [#87], [#76], [#77], [#78], [#79] |
| [#117] Store listings and compliance | [#62], [#44], [#70], [#107], [#108] |
| [#118] Cloud private alpha exit | [#74], [#69], [#93], [#61], [#98], [#101], [#110] |
| [#119] LAN device matrix | [#111] |
| [#120] Nearby device matrix | [#112], [#113], [#111] |
| [#121] Publish the API | [#105], [#96], [#106], [#76], [#77], [#78], [#79] |
| [#122] Security review | [#118] |
| [#123] Load and cost testing | [#118], [#109] |
| [#124] Public beta | [#114], [#91], [#92], [#116], [#119], [#120], [#107], [#108], [#97], [#115] |
| [#125] Production launch | [#124], [#122], [#123], [#102], [#121], [#117], [#97], [#71], [#62] |

## Critical path

The longest chains decide the schedule, so staff them first:

1. **Engine to cloud alpha:** [#36] → [#49] → [#57] → [#64] / [#65] → [#73] → [#98] → [#110] → [#118] → [#122] / [#123] → [#124] → [#125].
2. **App track feeding Hearts:** [#37] → [#51] / [#45] → [#54] → [#67] → [#80] → [#89] → [#110].
3. **Local and Nearby (highest schedule risk):** [#65] → [#72] → [#95] → [#104] → [#112] / [#113] → [#120] → [#124]. Run the device spike [#38] early so platform surprises land before [#104].
4. **External lead times:** start the domain ([#53]), Apple and Google developer accounts ([#69], [#107], [#108]), legal review ([#44]) and the Play closed-testing period ([#124]) early. Those clocks don't depend on code.

## Parallel lanes

Agents can work these lanes concurrently. Within a lane, follow the dependency table.

| Lane | Issues | Main paths |
| --- | --- | --- |
| Models | [#20], [#40], [#41], [#42], [#43], then [#84] | `spec/` |
| Engine | [#47], [#48], [#49], [#55], [#56], [#57], [#58], [#64], [#75] | `crates/rules-core`, `crates/ledger`, `crates/table` |
| Service | [#59], [#60], [#65], [#66], [#72], [#73], [#85], [#86], [#98], [#109] | `crates/auth`, `crates/invite`, `crates/store*`, `crates/service`, `crates/cli` |
| Games | [#50], [#76], [#77], [#78], [#79], [#114] | `crates/games/*` |
| App | [#51], [#67], [#68], [#80], [#81], [#82], [#87], [#88], [#99], [#100] | `app/lib/core`, `app/lib/api`, `app/lib/features/*` |
| Game UIs | [#89], [#90], [#91], [#92], [#116] | `app/lib/games/*` |
| Cloud | [#39], [#52], [#53], [#61], [#69], [#74], [#93], [#94], [#101], [#102], [#118] | `infra/`, `.github/workflows/` |
| Local | [#38], [#83], [#95], [#103], [#104], [#111], [#112], [#113], [#119], [#120] | `crates/host`, `crates/ffi`, `app/packages/*`, `app/lib/features/local` |
| API | [#45], [#54], [#96], [#105], [#106], [#121] | `api/`, `clients/`, `docs/api/` |
| Launch | [#44], [#62], [#70], [#71], [#97], [#107], [#108], [#115], [#117], [#122], [#123], [#124], [#125] | `site/`, `docs/legal/`, `store/`, `docs/runbooks/` |

## Repository layout and ownership

[#36] and [#37] create every directory below up front, so later tasks add files inside their own area instead of editing shared manifests. Each issue's **Writes** line is its write scope. Report before writing outside it ([parallel development](../.agents/skills/parallel-development/SKILL.md)).

```text
Cargo.toml, rust-toolchain.toml, deny.toml     # workspace (#36; shared)
crates/
  proto/          generated protobuf types (#45)
  rules-core/     cards, zones, deck, GameModule, visibility (#47, #55)
  ledger/         chip ledger; src/verified/ holds Verus code (#48, #46)
  table/          lifecycle, seating, command, flow, timer, chips, account (#49, #56, #57, #58, #64, #75, #63, #66, #84)
  games/          hearts, holdem, holdem-eval, bigtwo, euchre (#76, #79, #50, #77, #78)
  invite/         codes, HMAC index, rate limits, KMS trait (#60, #74)
  auth/           principals and verifiers (#59)
  store/          storage trait, contract tests, in-memory (#65)
  store-sqlite/   SQLite adapter (#72)
  store-firestore/ Firestore adapter (#74)
  service/        HTTP service library and dekki-server binary (#54, #73, #86)
  host/           local host daemon, pairing, Nearby envelope (#95, #103, #83)
  ffi/            C ABI for the embedded mobile host (#104)
  cli/            dekki test client (#85)
  testkit/        reference-model and random-walk helpers (#47 first; shared)
api/dekki/card/v1/   common, table, commands, per-game, history, account, service .proto files (#45)
app/                 Flutter app (#37)
  lib/core/          design system and components (#51)
  lib/api/           generated code, transport, sync layer (#45, #54, #67)
  lib/features/      home, join, lobby, table, history, settings, account, local
  lib/games/         hearts, holdem, bigtwo, euchre
  packages/          dekki_host (#104), dekki_nearby (#112, #113)
clients/dart, clients/ts   public starter clients (#96)
infra/bootstrap, infra/modules/{app,dns,web,ops}, infra/envs/{staging,production,sandbox}
site/                public info site (#62)
store/               store listing metadata and compliance answers (#117)
docs/rules/          pinned rules per game (#40, #41, #42, #76); also feeds the info site
docs/api/, docs/legal/, docs/runbooks/, docs/spikes/
```

Shared files and how to handle them:

- **`scripts/ci-checks.py` state budgets:** each new model adds one line to `MODEL_STATE_BUDGET`. Expect trivial rebase conflicts and keep the lines sorted.
- **`docs/architecture.md`:** each engine task adds or edits only its own action-to-handler table or named paragraph.
- **`api/` after [#45]:** each task edits only its own area file (for example `hearts.proto`). Changes to `common.proto` or `service.proto` go through whoever holds [#45]'s follow-ups, or are called out in the PR.
- **Workflows:** each executable area gets its own workflow file (`rust.yml`, `flutter.yml`, `terraform.yml`, …), so `ci.yml` stays stable. Add new required checks to the `main` ruleset after merge.
- **`crates/testkit`:** additive helpers only. Coordinate on its issue before changing an existing helper.

## Default technical choices

Spikes confirm these defaults or replace them. Record any change in the spike issue and in the [architecture](architecture.md).

| Area | Default | Confirmed by |
| --- | --- | --- |
| HTTP mapping | Connect protocol, unary only; binary and ProtoJSON; Connect-Dart and Connect-ES clients; axum server | [#54] |
| Proto codegen | `buf generate` into Rust (prost), Dart and TypeScript | [#45] |
| Rust | pinned stable toolchain, `cargo deny`, proptest for random walks, criterion for benchmarks | [#36] |
| Proofs | Verus for stack, pot and payout arithmetic | [#46] |
| Flutter state | one table-state stream per table from the sync layer; state library chosen in [#67] | [#67] |
| Web hosting | Firebase Hosting (Terraform) for `play.` and the apex info site | [#61], [#62] |
| Info site | a pinned static site generator in `site/`, rendering `docs/rules/` | [#62] |
| Domains | apex = info site; `play.` = web app and join links (`/j/ABCD-EFGH`); `api.` = service; `sandbox.` = sandbox; `staging.` subdomains | [#53] |
| Timers | Cloud Tasks in the cloud; in-process on the local host | [#75], [#94] |
| Mobile release | fastlane (or equivalent) from GitHub Actions to TestFlight and Play internal testing | [#107], [#108] |

## Decisions for the owner

Tasks propose a default in their PR. The owner confirms it before the task closes.

| Decision | Issue |
| --- | --- |
| Domain name and TLD | [#53] |
| Hold'em blind structure and dead-button rule | [#40] |
| Big Two: lead after hand 1; end of hand | [#41] |
| Euchre: stick-the-dealer vs. redeal; defending alone | [#42] |
| Which seats play a 4-seat game after a Hold'em switch | [#84] |
| Data retention periods | [#70] |
| Store name, copy, age rating, reviewer demo mode | [#117] |
| API schema license; public repository for the tagged module | [#121] |
| Beta quality thresholds | [#124] |

## Steps that need a person

Agents can prepare everything, but these steps need a human with the right account or device. Each one is noted in its issue body.

- Operator Terraform applies and GitHub environment approvals: [#39], [#52], [#93], [#102].
- Domain purchase and registrar delegation: [#53].
- Apple Developer Program, App Store Connect, Sign in with Apple: [#69], [#107], [#117].
- Google Play Console and the Play API service account: [#108], [#117].
- Physical Android and iOS devices: [#38], [#61], [#69], [#110], [#119], [#120].
- Legal review and a support mailbox: [#44].
- Buf registry organization, pub.dev and npm accounts: [#96], [#121].
- Alpha and beta testers, playtests, the assistive-technology pass: [#114], [#115], [#118], [#124].
- New required checks added to the `main` ruleset: [#36], [#37].

## Issue conventions

- Each task body has **Outcome**, **Acceptance criteria** and **Coordination** sections. Coordination lists the epic, **Depends on**, **Related**, **Writes** (owned paths), whether a model is needed, and any human steps.
- The first line is a **Flags:** list (`area:*`, `model-first`, `needs-human`, `needs-owner-decision`). Search on these flags until matching repository labels are created. Only `epic` exists as a label today.
- Claim an issue with [scripts/claim.sh](../scripts/claim.sh) before editing ([exclusive claims](development.md#exclusive-claims)). Tasks marked `model-first` follow the [model-first skill](../.agents/skills/model-first/SKILL.md). Their TLA+ change lands before or with the code, in the same issue.
- New work found along the way: search first, then file it under the right epic with its dependencies and add a row to the dependency table above.

[#20]: https://github.com/markjen/dekki/issues/20
[#21]: https://github.com/markjen/dekki/issues/21
[#22]: https://github.com/markjen/dekki/issues/22
[#23]: https://github.com/markjen/dekki/issues/23
[#24]: https://github.com/markjen/dekki/issues/24
[#25]: https://github.com/markjen/dekki/issues/25
[#26]: https://github.com/markjen/dekki/issues/26
[#27]: https://github.com/markjen/dekki/issues/27
[#28]: https://github.com/markjen/dekki/issues/28
[#29]: https://github.com/markjen/dekki/issues/29
[#30]: https://github.com/markjen/dekki/issues/30
[#31]: https://github.com/markjen/dekki/issues/31
[#32]: https://github.com/markjen/dekki/issues/32
[#33]: https://github.com/markjen/dekki/issues/33
[#34]: https://github.com/markjen/dekki/issues/34
[#35]: https://github.com/markjen/dekki/issues/35
[#36]: https://github.com/markjen/dekki/issues/36
[#37]: https://github.com/markjen/dekki/issues/37
[#38]: https://github.com/markjen/dekki/issues/38
[#39]: https://github.com/markjen/dekki/issues/39
[#40]: https://github.com/markjen/dekki/issues/40
[#41]: https://github.com/markjen/dekki/issues/41
[#42]: https://github.com/markjen/dekki/issues/42
[#43]: https://github.com/markjen/dekki/issues/43
[#44]: https://github.com/markjen/dekki/issues/44
[#45]: https://github.com/markjen/dekki/issues/45
[#46]: https://github.com/markjen/dekki/issues/46
[#47]: https://github.com/markjen/dekki/issues/47
[#48]: https://github.com/markjen/dekki/issues/48
[#49]: https://github.com/markjen/dekki/issues/49
[#50]: https://github.com/markjen/dekki/issues/50
[#51]: https://github.com/markjen/dekki/issues/51
[#52]: https://github.com/markjen/dekki/issues/52
[#53]: https://github.com/markjen/dekki/issues/53
[#54]: https://github.com/markjen/dekki/issues/54
[#55]: https://github.com/markjen/dekki/issues/55
[#56]: https://github.com/markjen/dekki/issues/56
[#57]: https://github.com/markjen/dekki/issues/57
[#58]: https://github.com/markjen/dekki/issues/58
[#59]: https://github.com/markjen/dekki/issues/59
[#60]: https://github.com/markjen/dekki/issues/60
[#61]: https://github.com/markjen/dekki/issues/61
[#62]: https://github.com/markjen/dekki/issues/62
[#63]: https://github.com/markjen/dekki/issues/63
[#64]: https://github.com/markjen/dekki/issues/64
[#65]: https://github.com/markjen/dekki/issues/65
[#66]: https://github.com/markjen/dekki/issues/66
[#67]: https://github.com/markjen/dekki/issues/67
[#68]: https://github.com/markjen/dekki/issues/68
[#69]: https://github.com/markjen/dekki/issues/69
[#70]: https://github.com/markjen/dekki/issues/70
[#71]: https://github.com/markjen/dekki/issues/71
[#72]: https://github.com/markjen/dekki/issues/72
[#73]: https://github.com/markjen/dekki/issues/73
[#74]: https://github.com/markjen/dekki/issues/74
[#75]: https://github.com/markjen/dekki/issues/75
[#76]: https://github.com/markjen/dekki/issues/76
[#77]: https://github.com/markjen/dekki/issues/77
[#78]: https://github.com/markjen/dekki/issues/78
[#79]: https://github.com/markjen/dekki/issues/79
[#80]: https://github.com/markjen/dekki/issues/80
[#81]: https://github.com/markjen/dekki/issues/81
[#82]: https://github.com/markjen/dekki/issues/82
[#83]: https://github.com/markjen/dekki/issues/83
[#84]: https://github.com/markjen/dekki/issues/84
[#85]: https://github.com/markjen/dekki/issues/85
[#86]: https://github.com/markjen/dekki/issues/86
[#87]: https://github.com/markjen/dekki/issues/87
[#88]: https://github.com/markjen/dekki/issues/88
[#89]: https://github.com/markjen/dekki/issues/89
[#90]: https://github.com/markjen/dekki/issues/90
[#91]: https://github.com/markjen/dekki/issues/91
[#92]: https://github.com/markjen/dekki/issues/92
[#93]: https://github.com/markjen/dekki/issues/93
[#94]: https://github.com/markjen/dekki/issues/94
[#95]: https://github.com/markjen/dekki/issues/95
[#96]: https://github.com/markjen/dekki/issues/96
[#97]: https://github.com/markjen/dekki/issues/97
[#98]: https://github.com/markjen/dekki/issues/98
[#99]: https://github.com/markjen/dekki/issues/99
[#100]: https://github.com/markjen/dekki/issues/100
[#101]: https://github.com/markjen/dekki/issues/101
[#102]: https://github.com/markjen/dekki/issues/102
[#103]: https://github.com/markjen/dekki/issues/103
[#104]: https://github.com/markjen/dekki/issues/104
[#105]: https://github.com/markjen/dekki/issues/105
[#106]: https://github.com/markjen/dekki/issues/106
[#107]: https://github.com/markjen/dekki/issues/107
[#108]: https://github.com/markjen/dekki/issues/108
[#109]: https://github.com/markjen/dekki/issues/109
[#110]: https://github.com/markjen/dekki/issues/110
[#111]: https://github.com/markjen/dekki/issues/111
[#112]: https://github.com/markjen/dekki/issues/112
[#113]: https://github.com/markjen/dekki/issues/113
[#114]: https://github.com/markjen/dekki/issues/114
[#115]: https://github.com/markjen/dekki/issues/115
[#116]: https://github.com/markjen/dekki/issues/116
[#117]: https://github.com/markjen/dekki/issues/117
[#118]: https://github.com/markjen/dekki/issues/118
[#119]: https://github.com/markjen/dekki/issues/119
[#120]: https://github.com/markjen/dekki/issues/120
[#121]: https://github.com/markjen/dekki/issues/121
[#122]: https://github.com/markjen/dekki/issues/122
[#123]: https://github.com/markjen/dekki/issues/123
[#124]: https://github.com/markjen/dekki/issues/124
[#125]: https://github.com/markjen/dekki/issues/125
