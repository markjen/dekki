# Dekki

This repository starts with a shared workflow for AI-assisted development.

- Codex reads `AGENTS.md` and discovers repository skills under `.agents/skills/`.
- Claude Code and Gemini CLI use their root instruction files to import the same guidance. Those instructions link to the shared skills.
- In another harness, load `AGENTS.md` as project instructions and open a linked skill when its workflow applies.

On Linux, run `bash scripts/install-rtk.sh` from the checkout and use `./scripts/rtk` to filter verbose command output. For example, run `./scripts/rtk git status --short`. Run `./scripts/rtk gain` to inspect estimated savings.

For parallel work, the coordinating session assigns independent deliverables and write scopes, then validates the combined result. Workers can run in different harnesses and use different models where those runtimes and credentials are available. See [parallel development](.agents/skills/parallel-development/SKILL.md).
