#!/usr/bin/env bash
# Install the pinned Linux x86_64 release and print the verifier path.
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
version=0.2026.11.22.1ce6a59
sha256=c955d5958877f4f907cce80aa996d4239a481984829d82e325938c7bf242b0db
destination="${1:-$repo_dir/.local/verus}/$version"
if [[ "$(uname -s)-$(uname -m)" != Linux-x86_64 ]]; then
  echo 'The pinned Verus archive targets Linux x86_64.' >&2
  exit 1
fi
if [[ -x "$destination/verus" ]]; then
  printf '%s\n' "$destination/verus"
  exit 0
fi

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
archive="$work/verus.zip"
curl --fail --silent --show-error --location --retry 3 \
  --output "$archive" \
  "https://github.com/verus-lang/verus/releases/download/release/$version/verus-$version-x86-linux.zip"
printf '%s  %s\n' "$sha256" "$archive" | sha256sum --check --status
unzip -q "$archive" -d "$work"
mkdir -p -- "$(dirname -- "$destination")"
mv -T -- "$work/verus-x86-linux" "$destination"
printf '%s\n' "$destination/verus"
