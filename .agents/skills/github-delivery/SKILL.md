---
name: github-delivery
description: Claim a Dekki GitHub issue, hand off a pull request, and retrieve concise CI evidence for independent review.
---

# GitHub delivery

1. Read [delivery](../../../docs/development.md). Search issues using narrow terms. Reuse an existing issue or create a short issue from the backlog form. Acquire the [exclusive issue claim](../../../docs/development.md#exclusive-claims) before editing. Record the agent ID, claim SHA, intended deliverable, acceptance checks and dependencies.
2. Open a PR against `main` with the linked issue, written scope and exact head SHA. Include relevant docs, spec and performance changes. Use the GitHub connector or `scripts/ci-brief.sh <PR>` for status, then fetch only the failed job and the relevant output.
3. Hand off using the issue/PR number, head SHA, paths, checks, and unresolved questions. The reviewer follows [review-pr](../review-pr/SKILL.md): it acquires the exclusive PR review claim, reloads the diff and current checks independently, records findings, and once the latest formal review says LAND and the required checks are green, anyone may land the reviewed commit — the reviewer need not be the one who merges. Leave the PR open if a required approval or check is missing. Release your claim by its SHA after completion or a recorded handoff.

> Review PR <number> at <head SHA> for issue <number>. Focus on <paths or behavior>. CI evidence lives at <run URL>. Report concrete findings with file and line references and identify any check or approval that prevents landing.
