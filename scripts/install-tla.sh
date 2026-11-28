#!/usr/bin/env bash
# Install the TLA+ tools pinned in .github/workflows/ci.yml into .local/lib.
# Keep the version and checksum identical to CI.
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
version=1.7.4
sha256=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
jar="$repo_dir/.local/lib/tla2tools.jar"

if [[ -f "$jar" ]] && printf '%s  %s\n' "$sha256" "$jar" | sha256sum --check --status; then
  printf 'tla2tools %s already installed\n' "$version"
  exit 0
fi

temp_dir="$(mktemp -d)"
trap 'rm -rf -- "$temp_dir"' EXIT
curl --fail --silent --show-error --location --retry 2 \
  --output "$temp_dir/tla2tools.jar" \
  "https://github.com/tlaplus/tlaplus/releases/download/v$version/tla2tools.jar"
printf '%s  %s\n' "$sha256" "$temp_dir/tla2tools.jar" | sha256sum --check
mkdir -p "$(dirname -- "$jar")"
install -m 0644 "$temp_dir/tla2tools.jar" "$jar"
printf 'tla2tools %s installed\n' "$version"
