#!/usr/bin/env bash
# PreToolUse(Bash): let RTK rewrite supported commands to compact-output forms.
# A no-op when RTK is not installed, so checkouts without it are unaffected.
# Prefer the repo-local install (.local/bin/rtk); a hook cannot export PATH
# to its parent session, so resolve the binary here instead of relying on
# a global symlink. Fall back to RTK on PATH for machines that have one.
repo_rtk="${CLAUDE_PROJECT_DIR:-.}/.local/bin/rtk"
if [[ -x "$repo_rtk" ]]; then
  exec "$repo_rtk" hook claude
fi
command -v rtk >/dev/null 2>&1 || exit 0
exec rtk hook claude
