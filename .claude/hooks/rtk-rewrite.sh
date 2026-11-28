#!/usr/bin/env bash
# PreToolUse(Bash): let RTK rewrite supported commands to compact-output forms.
# A no-op when RTK is not on PATH, so checkouts without it are unaffected.
command -v rtk >/dev/null 2>&1 || exit 0
exec rtk hook claude
