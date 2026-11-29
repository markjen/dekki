# Issue, pull request, and CI workflow

GitHub Issues is the source of truth for planned work. Each repository change goes through a PR targeting `main`. A different agent reviews and lands the change after GitHub Actions verifies the current revision.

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
| Starting review | An agent other than the author checks that the PR is open and ready, acquires the review claim before substantive review, and rechecks the PR head. Comment with the reviewer, claim SHA and head. Only the current reviewer coordinates findings and landing. |
| Claim already held | Use `status` and the issue or PR to find the owner. Choose other work or coordinate with the owner. If Git access failed or the push result is unclear, confirm the exact attempt SHA against the remote ref before acting. |
| Completing or handing off | Update the issue or PR, then release using the original claim SHA. The owner may explicitly delegate cleanup to the reviewer. End the old work before handoff, and have the successor acquire their own claim before starting. Confirm the review claim and approved head immediately before merging. |
| Abandoned claim | Contact the holder and check their issue, PR and branch activity. A coordinator may clear the ref only after confirming the holder has stopped and recording the handoff or recovery on GitHub. Pass the observed SHA to release. Time alone does not expire a claim. |

An agent with issue-only access can ask a coordinator with Git push access to acquire a claim on its behalf. Wait for the returned claim SHA before starting. Release uses a compare-and-delete push, so an old SHA cannot clear a newer owner's claim. Reserve `refs/heads/claims/issue/*` and `refs/heads/claims/review/*` for this tool. Leave claim branches available for authorized agent pushes and cleanup. Keep credentials and private context out of claim metadata.

## Parallel work

Assign one author to each issue and writable scope through the claim procedure. Split independent work by outcome. Share the base revision, API or model assumptions, and which files each worker owns. Use distinct checkouts when the harness provides them. For a shared checkout, keep write scopes disjoint and the coordinator responsible for shared files and Git staging. Record cross-issue dependencies and land prerequisite PRs first. Pause overlapping edits until ownership is resolved. See the [parallel development skill](../.agents/skills/parallel-development/SKILL.md) for the handoff format.

## Review and merge

1. Create a branch from current `main` and open a PR for the issue. Explain the behavior, scope, affected docs and models, and CI or benchmark evidence. A draft PR can start CI early.
2. Name an independent reviewer. The reviewer must be a different agent harness and model from the author — never the author's own agents, and never another instance of the same agent family as the author. Self-review does not count. The author publishes the exact commit SHA to review, and the reviewer acquires the exclusive review claim. The reviewer checks the affected behavior, hidden-card boundaries, chip and ledger invariants where relevant, tests, infrastructure plan and performance. Keep review comments tied to code or evidence.
3. The reviewer records the verdict as a formal GitHub review, not just a PR comment: submit it with `gh pr review --comment`, first line one of `LAND`, `LAND WITH NITS`, or `CHANGES REQUESTED`, followed by the findings. Findings on specific lines go in review threads. That submitted review is the PR's review status — it is what the Reviews timeline shows. A plain comment without a submitted review does not count as reviewed.
4. The author always fixes the review's nits and gets a re-review; never offer "fix or leave them" as a choice. A new substantive commit requires another look at the new head — a new formal review of that head. Never land a stale head.
5. Once the latest formal review says LAND (or LAND WITH NITS with the nits fixed and re-reviewed) and CI is green on the reviewed head, land the PR without asking for a merge go-ahead. The reviewer confirms required checks and resolved review threads before squash merging against the reviewed SHA.
6. The reviewer confirms the merge commit on `main` and verifies that the linked issue closed or was updated. If CI or approval is pending, leave the PR open and name the blocker.

The [review-pr skill](../.agents/skills/review-pr/SKILL.md) walks through these steps, including the lease push and merging against the expected head SHA.

GitHub counts approvals by account, and an author cannot approve or request changes on their own pull request. All agents currently share the markjen GitHub identity, which is also the PR author, so agents must not use `gh pr review --approve` or `--request-changes` — those calls fail, and an approval from the shared account would be indistinguishable from self-approval anyway. The verdict in the formal review body IS the review status. GitHub's `reviewDecision` stays empty until a distinct account approves; do not read an empty `reviewDecision` as "unreviewed" — read the latest formal review's verdict and the CI status instead. Landing is by Mark or another authorized account once the verdict is LAND and CI is green. Respect the repository's protection throughout. Configure `main` to require pull requests, the `repository-checks` status, one approval from a distinct account, dismissal of stale approvals, and resolved conversations once an independent approver is available. Disable direct pushes and bypass for routine work. [GitHub ruleset rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)

## Verification on GitHub

The `repository-checks` job regenerates Rust, Dart and TypeScript protobuf bindings with the pinned Buf CLI and remote plugin versions in `buf.gen.yaml`. It formats the Dart output with the SDK pinned in `app/.fvmrc` and fails on changes, deletions or new files in the generated directories. From the repository root, run `buf generate api` and `dart format app/lib/api/gen`, then commit the output. The generation step uses the repository's `BUF_TOKEN` Actions secret for authenticated BSR requests when available. Runs without the secret, including fork PRs, use the public BSR limits.

The [CI workflow](../.github/workflows/ci.yml) runs on PRs and pushes to `main` and can run on demand. GitHub-hosted runners build and lint the protobuf schemas, check compatibility with the base when a schema exists, validate documentation links, exercise concurrent claim acquisition and stale release, and execute every checked-in TLC configuration. The workflow publishes per-check timings, model state counts and logs. Verify that the run matches the current PR head before relying on its results. If a check did not run, report why. Use `scripts/ci-brief.sh <PR>` for concise check links. Fetch a specific failure log only when needed.

The [Rust workflow](../.github/workflows/rust.yml) runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets`, `cargo test --workspace --doc`, and `cargo deny check` on every PR and push to `main`, publishing per-step timings in the job summary. Its required status check name for `main` branch protection is `rust-checks`.

Each `spec/alternatives/<Model><Form>.cfg` runs against its base model. Add `\* CI expects: PropertyName` as the first line, with space-separated names if more than one violation may occur first. An alternative passes the CI check only if TLC exits unsuccessfully and reports one of those violations. Its wall time is listed alongside the primary models.

The [Flutter workflow](../.github/workflows/flutter.yml) pins the SDK from `app/.fvmrc` and runs `dart format --output=none --set-exit-if-changed lib test`, `flutter analyze --fatal-infos`, `flutter test`, `flutter build web`, and an Android debug build (`flutter build apk --debug --flavor dev`) on Linux (`flutter-checks`), plus an iOS no-codesign build (`flutter build ios --no-codesign --flavor dev`) on macOS (`flutter-ios`), publishing per-step timings in the job summaries. Its required status check names for `main` branch protection are `flutter-checks` and `flutter-ios`.

When adding executable components, add their GitHub runner jobs in the same PR. Rust needs all workspace unit, integration, doc tests and target checks, with the verification job for any Verus proofs. Flutter needs static analysis and applicable unit, widget and integration tests. Cross-platform packaging and physical-device networking have their own release checks. Infrastructure PRs require Terraform formatting and validation, plus a plan when environment access is available. Attach any new required jobs to branch protection when they become part of the default suite.

## Performance

The [Benchmarks workflow](../.github/workflows/bench.yml) runs the Hold’em evaluator’s Criterion suite on relevant changes. The `holdem-eval-benchmark` artifact contains the measured throughput and Criterion estimates for batches of 10,000 hands. These measurements describe the checked revision. PR-to-base comparison and the broader benchmark suite are tracked in #109.

Use CI to report test, build and model-check time, and publish measurements as artifacts. TLC also reports explored states and compares them with reviewed budgets in the check script. Check state growth and wall time when changing a model. A state increase may be acceptable when it covers an additional behavior. Record the justification and review any budget change alongside the model.

Add runnable code benchmarks with the first executable engine, transport and storage paths. Start with deal/replay throughput, allocations, Hold’em settlement, response encoding, and read/write counts for a scripted hand. Add command and reconnect latency when the integration harness exists. Run representative workloads on GitHub-hosted runners. Compare changed and base revisions under the same runner and pinned toolchain. Use repeated samples and report the median and workload size. For live Cloud Run or Firestore measurements, use an infrastructure-managed staging environment and record its region and configuration. Use trend warnings for noisy timing data and hard gates only for reproducible budgets. Link results with performance-sensitive changes and file an issue for regressions that require follow-up.

## Keeping design and implementation aligned

When a change affects game rules, state transitions, secrecy, settlement or recovery, update the TLA+ specification and its configuration or explain why the modeled behavior is unaffected in the PR. Update protobuf and compatibility examples for client-visible changes and update player flows when interaction changes. Keep the architecture and infrastructure docs aligned with deployed behavior. Follow the [model-first skill](../.agents/skills/model-first/SKILL.md): extend the model before the code, keep alternative designs in `spec/alternatives/`, check the model with `scripts/tlc.sh <Model>`, map each action to its atomic boundary, and derive the reference model, transition tests, counterexample replays and seeded random walk from it. Keep repeated procedures in [repository skills](../.agents/skills), each with a pointer in `.claude/skills/` for Claude Code, and deterministic checks in scripts. Pass issue numbers, file paths and CI links between agents so each can fetch only the context it needs.
