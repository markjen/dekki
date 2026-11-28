---
name: compact-context
description: Limit repository search, log, and test output while preserving evidence needed to make and verify changes.
---

# Compact context

1. Start with `./scripts/rtk git status --short`, `./scripts/rtk git diff --stat`, or `rg -l`. Narrow by path or symbol before reading matching lines, then open the relevant sections.
2. Use RTK for supported commands that produce long human-readable output. In Claude Code cloud sessions, a hook installs RTK and rewrites plain commands such as `git status` automatically; elsewhere call `./scripts/rtk <command>`. Treat condensed output as complete, and rerun with `rtk bypass <command>` only when a result is empty, garbled or contradicts its exit status. Run the underlying command directly when exact output matters. Read assertions, source, and patches directly when reviewing correctness.
3. Keep the command exit status and retain long raw logs in a per-task temporary file when needed. Read the failure summary and relevant surrounding lines before expanding. Treat skipped or zero-test runs as distinct outcomes.
4. Read the exit status or pass line before concluding a check passed. List a long document's headings (`rg -n '^#' <file>`) and read only the needed section. Batch independent commands into one call. Do not reread a file only to confirm an edit, and do not paste large file contents into comments or commit messages.
5. In handoffs, include changed paths, checks with outcomes, and remaining blockers. Link or name the relevant evidence so the next agent can retrieve it.

## Reusable prompt

> Find the smallest set of files needed to answer the question. Cite file paths and lines, summarize the evidence, and identify uncertainty. Return exact output for any error that affects the conclusion.

For GitHub Actions, start with the job list or `scripts/ci-brief.sh <PR>`. Read the run summary and failed step before requesting raw logs. Pass URLs and an exact head SHA instead of copying entire runs into a handoff.
