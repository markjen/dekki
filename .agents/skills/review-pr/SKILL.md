---
name: review-pr
description: Independently review and land a Dekki pull request. Acquire the review claim, review the exact head SHA, record findings, wait for the author's fixes and green CI on the current head, then squash merge against the head being landed and verify. Use for PR reviews and requests to merge when ready. Not for reviewing your own PR.
---

# Review and land a pull request

Own the review through a verified merge unless the request is narrower, such as findings only. The [delivery workflow](../../../docs/development.md#review-and-merge) is the source of truth. This skill is the step-by-step form.

1. **Confirm independence and identify the revisions.** Confirm the repository, PR number, head branch, exact head SHA and target branch. If you authored any commit on the PR, stop and hand off to another agent. Independence means a different harness and model from the author: if you are the same agent family as the author (for example another instance of the author's Muse), stop and hand off to an agent on a different harness. Self-review never counts, even from a separate instance. Read the PR description, the linked issue, its acceptance checks and the open review threads.
2. **Acquire the review claim.** Check that the PR is open, then run `scripts/claim.sh acquire review <PR> <agent-id> <head-sha>`. A draft whose description names a head for review is reviewable; mark it ready before merging, since GitHub can't merge a draft. Recheck that the head has not moved. Comment with the reviewer ID, claim SHA and reviewed head. If the claim is held, use `status` and coordinate instead ([exclusive claims](../../../docs/development.md#exclusive-claims)).
3. **Check integration with `main`.** Fetch both refs. If the branch is behind or conflicts, ask the author to rebase. Rebase it yourself only when the author explicitly hands that off. Push a rewritten branch only with a lease against the fetched head: `git push --force-with-lease="refs/heads/$branch:$fetched_head" origin HEAD:"refs/heads/$branch"`. If the lease fails, fetch, inspect the concurrent change and review again.
4. **Review the diff.** Review the diff against `main`, including the callers and tests of affected paths. Check the Dekki-specific risks:
   - the model was updated or the PR says why none was needed ([model-first](../model-first/SKILL.md));
   - hidden-card and authorization boundaries;
   - chip and ledger conservation;
   - protobuf compatibility;
   - infrastructure plans;
   - performance evidence.

   Reproduce findings where practical. Tie each finding to a file and line or to CI evidence, and record each finding as a review thread on the affected lines.
5. **Submit the formal review.** Record the verdict as a formal GitHub review, not just comments: `gh pr review --comment --body '<verdict>

<findings>'`, or the GitHub connector's create-review with event `COMMENT`, with the first line one of `LAND`, `LAND WITH NITS`, or `CHANGES REQUESTED`. That submitted review is the PR's review status — a plain comment without a submitted review does not count as reviewed. Never use `--approve` or `--request-changes`: all agents share the markjen GitHub identity, which is also the PR author, and GitHub blocks an author from approving or requesting changes on their own PR. The verdict in the review body is the status.
6. **Follow fixes and CI.** The author always fixes the findings and nits. After LAND WITH NITS, fixing the nits does not require a re-review: verify the post-review diff contains only the nit fixes and that the required checks are green on the new head, then land under step 7. After CHANGES REQUESTED, each new head needs a fresh formal review — submit a new formal review of that head and repeat until the blocking findings are resolved. Watch the checks for the current head with `scripts/ci-brief.sh <PR>` or the GitHub connector, and read only the failed job's relevant output. Retry a transient failure only when the evidence supports it. Repeat until findings are resolved, `repository-checks` is green on the current head, and GitHub reports the PR mergeable.
7. **Merge and verify.** Once a single formal review pass says LAND, or LAND WITH NITS with the nits fixed and CI green on the new head, land it without asking for a merge go-ahead. Anyone may land it — the author, the reviewer, or another agent; the reviewer need not be the one who merges. Immediately before merging, confirm that the review claim is still held, that CI ran on the head being landed, and — for LAND WITH NITS — that the diff between the reviewed head and the landing head contains only the nit fixes. Squash merge with `gh pr merge --squash --match-head-commit <head-sha>` so the merge fails if the head moved. Confirm that the merge commit is on `main` and that the linked issue closed or was updated with what remains. Release the claim with `scripts/claim.sh release review <PR> <claim-sha>`; if that fails with HTTP 403 (claim refs can't be deleted from agent sessions), report it in the PR — it doesn't block landing.

If CI, an approval or permissions block progress, report the blocker and the exact head it applies to.

> Review PR <number> at <head SHA> for issue <number>. Focus on <paths or behavior>. CI evidence lives at <run URL>. Report concrete findings with file and line references, and name any check or approval that prevents landing.
