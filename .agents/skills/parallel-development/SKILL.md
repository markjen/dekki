---
name: parallel-development
description: Coordinate independent work across coding agents, models, and harnesses with clear write ownership and compact handoffs.
---

# Parallel development

1. The coordinating agent defines acceptance checks and splits independent work by deliverable and file ownership. Give read-only investigation and review to workers when edits would overlap.
2. Use the harness's available delegation mechanism or separately launched sessions. Record each worker's harness, model, task, and writable paths. Use disjoint writable paths for concurrent work in a shared checkout. Assign shared files, lockfiles, integration, and staging to the coordinator. Use the checkout provided by each cloud task and create worktrees only by explicit user request.
3. In a separate checkout, return the branch or patch reference and the starting revision. In a shared checkout, report the changed paths and leave the changes in place. Give concurrent services distinct ports and keep temporary output per worker.
4. The coordinator reviews each result, resolves overlaps serially, and runs checks on the combined changes. A worker reports a dependency or overlap before expanding its write scope.

## Worker prompt

> Deliver <outcome> and verify <check>. Read <paths> and write only <owned paths>. The assigned harness and model are <harness and model>. Preserve concurrent changes. Return changed paths, the check and its outcome, and any blockers. For a separate checkout include its base revision and branch or patch reference.

Acquire the [exclusive issue claim](../../../docs/development.md#exclusive-claims) before starting work, then keep the issue updated with the author and PR. Before handing off, share the final head SHA and GitHub run result. A different agent acquires the PR review claim, reviews the diff and lands the PR under the [merge workflow](../../../docs/development.md#review-and-merge).
