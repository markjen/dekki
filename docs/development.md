# Issue, pull request, and CI workflow

GitHub Issues is the source of truth for planned work. Each repository change goes through a PR targeting `main`. A different agent reviews the change after GitHub Actions verifies the current revision; once the latest formal review says LAND and the required checks are green, anyone may land it, including the author, the reviewer, or another agent.

## Backlog and permissions

Search for an existing issue before creating one. Give each issue an outcome, acceptance criteria, affected areas, and dependencies. Leave sizing and design detail proportional to the work. Add the owner and current branch or PR when claiming an issue. Record blockers, changed scope and follow-up work on the issue. Use closing keywords only when the PR delivers the issue's acceptance criteria. Leave partially completed issues open with a link and what remains.

Anyone who can access the public issue tracker can propose work and edit their own issues. Authorized agents may use the repository connector or an assigned GitHub identity to create, update and comment on issues within scope without asking again. For human or agent identities that need to manage the shared backlog, grant the minimum supported role. GitHub's **Triage** role is available to organization repositories. On a personal repository, use public issue submissions and progress comments for contributors who only need to propose work. Give trusted collaborators who need broader edits the repository's collaborator access, which also permits code writes. Scoped automation can use a GitHub App installed only on Dekki with `Issues: write`. Add pull request and contents permissions separately for agents performing those actions. Repository owners manage identities and grants. [GitHub personal repository permission levels](https://docs.github.com/en/account-and-profile/reference/personal-account-permission-levels) · [GitHub organization repository roles](https://docs.github.com/en/organizations/managing-user-access-to-your-organizations-repositories/managing-repository-roles/repository-roles-for-an-organization)

## Exclusive claims

Use [scripts/claim.sh](../scripts/claim.sh) from a checkout whose `origin` points at the shared Dekki repository. Pick a public agent ID that distinguishes the active session even if multiple agents use the same GitHub account. The command atomically creates one Git ref for the issue or PR and returns its claim SHA. The first successful creation wins. GitHub assignments and comments show ownership and progress. The active ref decides who can proceed.

```sh
scripts/claim.sh acquire issue 42 codex/session-a "$work_base_sha"
claim_sha=$(scripts/claim.sh acquire review 43 claude/session-b "$pr_head_sha")
scripts/claim.sh status review 43
scripts/claim.sh release review 43 "$claim_sha"
```

Set `work_base_sha` to the full commit planned as the base for the issue branch, and `pr_head_sha` to the full current PR head. The last argument to `acquire` is the work base or review head revision. The command prints a separate **claim SHA** to retain for release. A review claim is keyed by PR number. It stays exclusive when the author's head changes, so the same reviewer can recheck the new SHA or explicitly hand off. Issue and review claims use separate refs.

| When | Who proceeds |
| --- | --- |
| Starting issue work | Check that the issue is open, acquire the claim before editing, then verify it is still open. Comment with the agent ID, claim SHA, scope, and branch or PR. Keep the claim through delivery or explicit handoff. |
| Starting review | An agent other than the author checks that the PR is open — a draft whose description names a head for review is reviewable — acquires the review claim before substantive review, and rechecks the PR head. Comment with the reviewer, claim SHA and head. Only the current reviewer coordinates findings; once the latest formal review says LAND and the required checks are green, anyone may land. |
| Claim already held | Use `status` and the issue or PR to find the owner. Choose other work or coordinate with the owner. If Git access failed or the push result is unclear, confirm the exact attempt SHA against the remote ref before acting. |
| Completing or handing off | Update the issue or PR, then release using the original claim SHA. The owner may explicitly delegate cleanup to the reviewer. End the old work before handoff, and have the successor acquire their own claim before starting. Confirm the review claim and approved head immediately before merging. |
| Abandoned claim | Contact the holder and check their issue, PR and branch activity. A coordinator may clear the ref only after confirming the holder has stopped and recording the handoff or recovery on GitHub. Pass the observed SHA to release. Time alone does not expire a claim. |

An agent with issue-only access can ask a coordinator with Git push access to acquire a claim on its behalf. Wait for the returned claim SHA before starting. Release uses a compare-and-delete push, so an old SHA cannot clear a newer owner's claim. Reserve `refs/heads/claims/issue/*` and `refs/heads/claims/review/*` for this tool. Leave claim branches available for authorized agent pushes and cleanup. Keep credentials and private context out of claim metadata.

## Parallel work

Assign one author to each issue and writable scope through the claim procedure. Split independent work by outcome. Share the base revision, API or model assumptions, and which files each worker owns. Use distinct checkouts when the harness provides them. For a shared checkout, keep write scopes disjoint and the coordinator responsible for shared files and Git staging. Record cross-issue dependencies and land prerequisite PRs first. Pause overlapping edits until ownership is resolved. See the [parallel development skill](../.agents/skills/parallel-development/SKILL.md) for the handoff format.

## Review and merge

1. Create a branch from current `main` and open a PR for the issue. Explain the behavior, scope, affected docs and models, and CI or benchmark evidence. A draft PR can start CI early.
2. Name an independent reviewer. The reviewer must be a different agent instance than the author — the author must not review their own PR. A separate Muse instance may review a PR and that counts as "reviewed"; outside review (Claude/Codex/Gemini) is welcome but no longer required. (Rule updated Nov 30, 2026; supersedes the Nov 28 no-self-review rule.) The author publishes the exact commit SHA to review, and the reviewer acquires the exclusive review claim before substantive review. The reviewer checks the affected behavior, hidden-card boundaries, chip and ledger invariants where relevant, tests, infrastructure plan and performance. Keep review comments tied to code or evidence. The reviewer records the verdict as a formal review via `gh pr review --comment` with first line one of `LAND`, `LAND WITH NITS`, or `CHANGES REQUESTED`, never `--approve`/`--request-changes` (all agents share the markjen GitHub identity, which is also the PR author, so GitHub blocks self-approval).
3. The reviewer records the verdict as a formal GitHub review, not just a PR comment: submit it with `gh pr review --comment`, or the GitHub connector's create-review with event `COMMENT`, first line one of `LAND`, `LAND WITH NITS`, or `CHANGES REQUESTED`, followed by the findings. Findings on specific lines go in review threads. That submitted review is the PR's review status — it is what the Reviews timeline shows. A plain comment without a submitted review does not count as reviewed.
4. The author always fixes the review's nits; never offer "fix or leave them" as a choice. Fixing nits does not require a re-review: after a LAND WITH NITS verdict, fix the nits, verify the required checks are green on the new head, and land. The post-review diff must contain only the nit fixes; any other change needs a fresh review. A CHANGES REQUESTED verdict is different — fix the blocking findings and get a re-review on the new head before landing. Never land a stale head.
5. A PR is ready to land after a single review pass: once the latest formal review says LAND, or LAND WITH NITS with the nits fixed and CI green on the new head, land the PR without asking for a merge go-ahead. Anyone may land it — the author, the reviewer, or another agent; the author still can't approve their own work. Whoever lands it confirms required checks and resolved review threads, confirms the post-review diff contains only the nit fixes (for LAND WITH NITS), and squash merges against the head being landed — the reviewed SHA for LAND, the nit-fix head for LAND WITH NITS.
6. Whoever lands the PR confirms the merge commit on `main` and verifies that the linked issue closed or was updated. If CI or approval is pending, leave the PR open and name the blocker.

Merges to `main` deploy to staging automatically. A green staging end-to-end run promotes the same digest to production with no manual approval (see #93).

The [review-pr skill](../.agents/skills/review-pr/SKILL.md) walks through these steps, including the lease push and merging against the expected head SHA.

GitHub counts approvals by account, and an author cannot approve or request changes on their own pull request. All agents currently share the markjen GitHub identity, which is also the PR author, so agents must not use `gh pr review --approve` or `--request-changes` — those calls fail, and an approval from the shared account would be indistinguishable from self-approval anyway. The verdict in the formal review body IS the review status. GitHub's `reviewDecision` stays empty until a distinct account approves; do not read an empty `reviewDecision` as "unreviewed" — read the latest formal review's verdict and the CI status instead. Once the verdict is LAND and CI is green, anyone may land the PR, including the author, the reviewer, or another agent. Respect the repository's protection throughout. Configure `main` to require pull requests, the required checks `repository-checks`, `rust-checks`, `flutter-checks`, and `flutter-ios`, and resolved conversations. Disable direct pushes and bypass for routine work. One approval from a distinct account is a later option once a second account exists; do not require it now, since all agents share one identity and it would make every PR unmergeable. [GitHub ruleset rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)

## Verification on GitHub

The `repository-checks` job regenerates Rust, Dart and TypeScript protobuf bindings with the pinned Buf CLI and remote plugin versions in `buf.gen.yaml`. It formats the Dart output with the SDK pinned in `app/.fvmrc` and fails on changes, deletions or new files in the generated directories. From the repository root, run `buf generate api` and `dart format app/lib/api/gen`, then commit the output. The generation step uses the repository's `BUF_TOKEN` Actions secret for authenticated BSR requests when available. Runs without the secret, including fork PRs, use the public BSR limits.

The [CI workflow](../.github/workflows/ci.yml) runs on PRs and pushes to `main` and can run on demand. GitHub-hosted runners build and lint the protobuf schemas, check compatibility with the base when a schema exists, validate documentation links, exercise concurrent claim acquisition and stale release, and execute every checked-in TLC configuration. The workflow publishes per-check timings, model state counts and logs. Verify that the run matches the current PR head before relying on its results. If a check did not run, report why. Use `scripts/ci-brief.sh <PR>` for concise check links. Fetch a specific failure log only when needed.

The `ci-brief.sh` review summary shows the latest formal verdict or GitHub review state per account, with the reviewed commit. It marks reviews on an earlier head so you can apply the review rules above.

The [Rust workflow](../.github/workflows/rust.yml) runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets`, `cargo test --workspace --doc`, and `cargo deny check` on every PR and push to `main`, publishing per-step timings in the job summary. Its required status check name for `main` branch protection is `rust-checks`. The same workflow's `verus` job verifies the Verus proofs in `crates/ledger/src/verified/`; it is advisory, not a required check, so a red `verus` run does not block a merge — investigate it rather than ignoring it. If it should gate merges, add it to the required set in branch protection first.

Each `spec/alternatives/<Model><Form>.cfg` runs against its base model. Add `\* CI expects: PropertyName` as the first line, with space-separated names if more than one violation may occur first. An alternative passes the CI check only if TLC exits unsuccessfully and reports one of those violations. Its wall time is listed alongside the primary models.

The [Flutter workflow](../.github/workflows/flutter.yml) pins the SDK from `app/.fvmrc` and runs `dart format --output=none --set-exit-if-changed lib test`, `flutter analyze --fatal-infos`, `flutter test`, `flutter build web`, and an Android debug build (`flutter build apk --debug --flavor dev`) on Linux (`flutter-checks`), plus an iOS no-codesign build (`flutter build ios --no-codesign --flavor dev`) on macOS (`flutter-ios`), publishing per-step timings in the job summaries. Its required status check names for `main` branch protection are `flutter-checks` and `flutter-ios`.

When adding executable components, add their GitHub runner jobs in the same PR. Rust needs all workspace unit, integration, doc tests and target checks, with the verification job for any Verus proofs. Flutter needs static analysis and applicable unit, widget and integration tests. Cross-platform packaging and physical-device networking have their own release checks. Infrastructure PRs require Terraform formatting and validation, plus a plan when environment access is available. Attach any new required jobs to branch protection when they become part of the default suite.

## Performance

The [Benchmarks workflow](../.github/workflows/bench.yml) runs on pull
requests and pushes to `main` when benchmarked code or the workflow changes.
It runs the suites below on GitHub-hosted runners under the pinned
toolchain (`rust-toolchain.toml`):

| Suite | Bench | What it measures |
| --- | --- | --- |
| `holdem-eval` | `crates/games/holdem-eval/benches/eval.rs` (Criterion) | Evaluator throughput over batches of 10,000 hands |
| `holdem` | `crates/games/holdem/benches/hand.rs` (Criterion) | Full-hand play and Hold'em settlement throughput |
| `sqlite-commit` | `crates/store-sqlite/benches/commit.rs` | SQLite commit latency and logical row writes per scripted hand |
| `deal-replay` | `crates/table/benches/deal_replay.rs` | Mini-game deal and snapshot-replay throughput (#109) |
| `allocations` | `crates/table/benches/allocations.rs` | Heap allocations and bytes per mini-game hand (#109) |
| `encoding` | `crates/service/benches/encoding.rs` | Response encode time and size for the hot responses (#109) |
| `scripted-hand-store` | `crates/store/benches/scripted_hand.rs` | Logical store reads/writes per scripted hand (#109) |
| `ledger-head-size` | `crates/ledger/benches/head_size.rs` | Ledger head JSON size after 1/10/50/100/200 scripted hands (#294) |

Each suite runs repeated samples and reports the median and workload size.
The hand-rolled suites (`deal-replay`, `allocations`, `encoding`,
`scripted-hand-store`) print one `DEKKI_BENCH_JSON` line per metric; the
Criterion and commit suites publish their usual artifacts. Every suite
job uploads its raw log as an artifact (14-day retention); the `compare`
job uploads none — it posts the comparison table as a PR comment.

### Reading the comparison table

On pull requests the `compare` job runs the same suites on the PR revision
and on the base revision, then posts (and updates on later pushes) one
comment with a summary table: benchmark, metric, PR median, base median,
change, and verdict. A bench that does not exist at the base revision is
reported as new, with no baseline. The rules:

* **Timings and sizes are trend warnings.** A timing or encoded size more
  than 20% above the base median warns in the table; it never fails the
  job. Runner timings are noisy — re-run before acting on a warning, and
  file an issue for a regression that needs follow-up.
* **Allocations are a warning-only trend.** Allocations and bytes per hand
  are exact for the scripted hand, so any increase over the base warns in
  the table; it never fails the job.
* **Store read/write counts are hard gates.** The counts in
  `scripted_hand_store` are exact for the scripted hand, so any increase
  over the base fails the `compare` job. A count change means the
  command/store path does more work per hand — investigate before landing.

### Running benchmarks locally

```sh
DEKKI_BENCH=1 cargo test --release --locked -p dekki-table --features testgame \
  --bench deal_replay -- --nocapture --test-threads=1
DEKKI_BENCH=1 cargo test --release --locked -p dekki-table --features testgame \
  --bench allocations -- --nocapture --test-threads=1
DEKKI_BENCH=1 cargo test --release --locked -p dekki-service --bench encoding \
  -- --nocapture --test-threads=1
DEKKI_BENCH=1 cargo test --release --locked -p dekki-store --features testgame \
  --bench scripted_hand -- --nocapture --test-threads=1
cargo test --release --locked -p dekki-ledger --bench head_size \
  -- --nocapture --test-threads=1
```

Run the hand-rolled suites with `cargo test --release`, not `cargo bench`:
they are `#[test]`s, and `cargo bench` only executes `#[bench]` functions, so
it would report them ignored and print no results. (The Criterion suites do
run under `cargo bench`.)

`DEKKI_BENCH=1` selects the full measurement (7 samples); without it each
bench runs a small smoke workload — that is also what
`cargo test --all-targets` runs, since bench targets execute under
`cargo test`. Use `--test-threads=1`: the allocations bench counts through
one global allocator, and serial runs keep timings comparable.

Use CI to report test, build and model-check time, and publish measurements as artifacts. TLC also reports explored states and compares them with reviewed budgets in the check script. Check state growth and wall time when changing a model. A state increase may be acceptable when it covers an additional behavior. Record the justification and review any budget change alongside the model.

The benchmark list in #109 is complete: deal/replay throughput,
allocations, Hold'em settlement (in `hand.rs`, landed with #234),
response encoding, and read/write counts for a scripted hand. What is not
built yet is command and reconnect latency — that needs the integration
harness (#98). For live Cloud Run or Firestore measurements, use an
infrastructure-managed staging environment and record its region and
configuration. Link results with performance-sensitive changes and file an
issue for regressions that require follow-up.

## Keeping design and implementation aligned

When a change affects game rules, state transitions, secrecy, settlement or recovery, update the TLA+ specification and its configuration or explain why the modeled behavior is unaffected in the PR. Update protobuf and compatibility examples for client-visible changes and update player flows when interaction changes. Keep the architecture and infrastructure docs aligned with deployed behavior. Follow the [model-first skill](../.agents/skills/model-first/SKILL.md): extend the model before the code, keep alternative designs in `spec/alternatives/`, check the model with `scripts/tlc.sh <Model>`, map each action to its atomic boundary, and derive the reference model, transition tests, counterexample replays and seeded random walk from it. Keep repeated procedures in [repository skills](../.agents/skills), each with a pointer in `.claude/skills/` for Claude Code, and deterministic checks in scripts. Pass issue numbers, file paths and CI links between agents so each can fetch only the context it needs.
