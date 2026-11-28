#!/usr/bin/env bash
set -euo pipefail

claim="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/claim.sh"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
git init --quiet --bare "$tmp/server.git"
git init --quiet "$tmp/client"
cd "$tmp/client"
git config user.name 'Dekki CI'
git config user.email 'ci@dekki.invalid'
git remote add origin "$tmp/server.git"
revision=$(git commit-tree "$(git mktree </dev/null)" -m 'Example revision')

"$claim" acquire issue 42 agent-a "$revision" >"$tmp/a" 2>"$tmp/a.log" &
first=$!
"$claim" acquire issue 42 agent-b "$revision" >"$tmp/b" 2>"$tmp/b.log" &
second=$!
wins=0
if wait "$first"; then wins=$((wins + 1)); fi
if wait "$second"; then wins=$((wins + 1)); fi
if [[ "$wins" != 1 ]]; then
  cat "$tmp/a.log" "$tmp/b.log" >&2
  echo "Expected one successful claim, got $wins." >&2
  exit 1
fi
winner=$(cat "$tmp/a" "$tmp/b")
[[ "$("$claim" status issue 42)" == "$winner" ]]

review=$("$claim" acquire review 42 reviewer "$revision")
"$claim" release issue 42 "$winner"
replacement=$("$claim" acquire issue 42 agent-c "$revision")
if "$claim" release issue 42 "$winner"; then
  echo "An old owner released the replacement claim." >&2
  exit 1
fi
[[ "$("$claim" status issue 42)" == "$replacement" ]]
[[ "$("$claim" status review 42)" == "$review" ]]
"$claim" release issue 42 "$replacement"
"$claim" release review 42 "$review"
[[ -z "$("$claim" status issue 42)" ]]
[[ -z "$("$claim" status review 42)" ]]
echo 'Verified one winner, separate claim scopes, and safe release.'
