#!/usr/bin/env bash
# Print a PR's URL, head SHA, merge state and latest review per reviewer, then
# one line per check run on that head. Uses only the REST API, because GitHub
# GraphQL is unavailable in some agent sessions.
set -euo pipefail

if [[ $# -ne 1 || ! "$1" =~ ^[1-9][0-9]*$ ]]; then
  echo "Usage: scripts/ci-brief.sh <pull-request-number>" >&2
  exit 2
fi

remote=$(git remote get-url origin)
repo=${remote#*github.com[:/]}
repo=${repo%.git}
pr=$(gh api "repos/$repo/pulls/$1")
head=$(jq -r .head.sha <<<"$pr")
reviews=$(gh api --paginate "repos/$repo/pulls/$1/reviews" --jq \
  '.[] | select(.state != "COMMENTED") | "\(.user.login)=\(.state)"' \
  | awk -F= '{last[$1]=$2} END {for (u in last) printf "%s%s=%s", (n++ ? "," : ""), u, last[u]}')
jq -r --arg reviews "$reviews" '[.html_url, .head.sha, .mergeable_state, $reviews] | @tsv' <<<"$pr"
gh api --paginate "repos/$repo/commits/$head/check-runs" --jq \
  '.check_runs[] | [(.conclusion // .status), .name, .html_url] | @tsv'
