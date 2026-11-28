#!/usr/bin/env bash
# Cloud sessions only: install the pinned RTK output filter and the pinned
# TLA+ tools (same version and checksum as CI) into the ignored .local/ tree.
# Local machines run scripts/install-rtk.sh and scripts/install-tla.sh by hand.
set -euo pipefail

[[ "${CLAUDE_CODE_REMOTE:-}" == "true" ]] || exit 0
cd "${CLAUDE_PROJECT_DIR:-.}"

# Each installer is idempotent and checksum-verified. A failed download
# must not block the session, so report it and continue.
bash scripts/install-rtk.sh >/dev/null || echo "session-start: RTK install failed" >&2
bash scripts/install-tla.sh >/dev/null || echo "session-start: TLA+ tools install failed" >&2

# No symlink into /usr/local/bin: it would replace any global rtk, let
# another checkout change what this one executes, and break the global
# command if the checkout is removed. The PreToolUse hook resolves the
# repo-local .local/bin/rtk itself, so nothing needs to be on PATH.
