# Development workflow

- Use the existing checkout in each cloud task. Create a Git worktree only when the user explicitly asks for one.
- Start with Git status and targeted search. Follow instructions closest to the files you change. Preserve existing work and run the relevant checks before handing off.
- Use `./scripts/rtk git status --short` and `./scripts/rtk git diff --stat` for concise inspection when RTK is installed. Use raw commands for exact output, machine-readable results, or missing diagnostics. Install with `bash scripts/install-rtk.sh`.
- Read [compact context](.agents/skills/compact-context/SKILL.md) for large searches, logs, and test output.
- Read [parallel development](.agents/skills/parallel-development/SKILL.md) when coordinating independent work across agents, models, or harnesses.
