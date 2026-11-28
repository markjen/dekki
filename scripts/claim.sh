#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo "Usage: claim.sh acquire <issue|review> <number> <agent-id> <40-char-revision>" >&2
  echo "       claim.sh status <issue|review> <number>" >&2
  echo "       claim.sh release <issue|review> <number> <claim-sha>" >&2
  exit 2
}

[[ $# -ge 3 ]] || usage
action=$1
kind=$2
number=$3
[[ "$kind" == issue || "$kind" == review ]] || usage
[[ "$number" =~ ^[1-9][0-9]*$ ]] || usage
ref="refs/heads/claims/$kind/$number"

current_claim() {
  local result
  result=$(git ls-remote --refs origin "$ref") || return
  if [[ -n "$result" ]]; then
    printf '%s\n' "${result%%$'\t'*}"
  fi
}

case "$action" in
  acquire)
    [[ $# -eq 5 ]] || usage
    [[ "$4" =~ ^[a-zA-Z0-9][a-zA-Z0-9/@_.:-]{0,79}$ ]] || usage
    [[ "$5" =~ ^[0-9a-f]{40}$ ]] || usage
    nonce=$(od -An -N16 -tx1 /dev/urandom | tr -d '[:space:]')
    tree=$(git mktree </dev/null)
    claim=$(printf 'Claim %s #%s\n\nAgent: %s\nRevision: %s\nNonce: %s\n' \
      "$kind" "$number" "$4" "$5" "$nonce" | git commit-tree "$tree")
    printf 'Claim attempt %s for %s\n' "$claim" "$ref" >&2
    if git push --quiet --force-with-lease="$ref:" origin "$claim:$ref"; then
      printf '%s\n' "$claim"
    else
      holder=$(current_claim)
      if [[ "$holder" != "$claim" ]]; then
        printf 'Claim unavailable. Current claim: %s\n' "${holder:-none}" >&2
        exit 1
      fi
      # The server created this claim before the push response was lost.
      printf '%s\n' "$claim"
    fi
    ;;
  status)
    [[ $# -eq 3 ]] || usage
    current_claim
    ;;
  release)
    [[ $# -eq 4 ]] || usage
    [[ "$4" =~ ^[0-9a-f]{40}$ ]] || usage
    git push --quiet --force-with-lease="$ref:$4" origin ":$ref"
    ;;
  *) usage ;;
esac
