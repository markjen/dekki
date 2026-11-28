#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || ! "$1" =~ ^[1-9][0-9]*$ ]]; then
  echo "Usage: scripts/ci-brief.sh <pull-request-number>" >&2
  exit 2
fi

gh pr view "$1" --json url,headRefOid,reviewDecision --jq \
  '[.url, .headRefOid, (.reviewDecision // "")] | @tsv'
exec gh pr checks "$1" --json name,state,link --jq \
  '.[] | [.state, .name, .link] | @tsv'
