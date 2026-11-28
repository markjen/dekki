---
name: review-pr
description: Independently review and land a Dekki pull request. Acquire the review claim, review the exact head SHA, record findings, wait for the author's fixes and green CI on the current head, then squash merge against the reviewed SHA and verify. Use for PR reviews and requests to merge when ready. Not for reviewing your own PR.
---

# Review and land a pull request

Own the review through a verified merge unless the request is narrower, such as findings only. The [delivery workflow](../../../docs/development.md#review-and-merge) is the source of truth. This skill is the step-by-step form.

1. **Confirm independence and identify the revisions.** Confirm the repository, PR number, head branch, exact head SHA and target branch. If you authored any commit on the PR, stop and hand off to another agent. Read the PR description, the linked issue, its acceptance checks and the open review threads.
2. **Acquire the review claim.** Check that the PR is open and ready, then run `scripts/claim.sh acquire review <PR> <agent-id> <head-sha>`. Recheck that the head has not moved. Comment with the reviewer ID, claim SHA and reviewed head. If the claim is held, use `status` and coordinate instead ([exclusive claims](../../../docs/development.md#exclusive-claims)).
3. **Check integration with `main`.** Fetch both refs. If the branch is behind or conflicts, ask the author to rebase. Rebase it yourself only when the author explicitly hands that off. Push a rewritten branch only with a lease against the fetched head: `git push --force-with-lease="refs/heads/$branch:$fetched_head" origin HEAD:"refs/heads/$branch"`. If the lease fails, fetch, inspect the concurrent change and review again.
4. **Review the diff.** Review the diff against `main`, including the callers and tests of affected paths. Check the Dekki-specific risks:
   - the model was updated or the PR says why none was needed ([model-first](../model-first/SKILL.md));
   - hidden-card and authorization boundaries;
   - chip and ledger conservation;
   - protobuf compatibility;
   - infrastructure plans;
   - performance evidence.

   Reproduce findings where practical. Tie each finding to a file and line or to CI evidence, and record it as a PR review comment.
5. **Follow fixes and CI.** The author addresses the findings. Each new substantive commit means a new head to review. Watch the checks for the current head with `scripts/ci-brief.sh <PR>` or the GitHub connector, and read only the failed job's relevant output. Retry a transient failure only when the evidence supports it. Repeat until findings are resolved, `repository-checks` is green on the current head, and GitHub reports the PR mergeable.
6. **Merge and verify.** Immediately before merging, confirm that the review claim is still yours, that the head equals the reviewed SHA, and that CI ran on that SHA. Squash merge with `gh pr merge --squash --match-head-commit <reviewed-sha>` so the merge fails if the head moved. Confirm that the merge commit is on `main` and that the linked issue closed or was updated with what remains. Release the claim with `scripts/claim.sh release review <PR> <claim-sha>`.

When agents share one GitHub identity, post findings as a comment, not an approval. Where protection requires a distinct approver, leave the PR open and name who can approve. If CI, an approval or permissions block progress, report the blocker and the exact head it applies to.

> Review PR <number> at <head SHA> for issue <number>. Focus on <paths or behavior>. CI evidence lives at <run URL>. Report concrete findings with file and line references, and name any check or approval that prevents landing.
