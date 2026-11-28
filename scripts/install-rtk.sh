#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
version=1.2.1
if [[ "$("$repo_dir/.local/bin/rtk" --version 2>/dev/null)" == "rtk $version" ]]; then
  printf 'rtk %s already installed\n' "$version"
  exit 0
fi
case "$(uname -s)/$(uname -m)" in
  Linux/x86_64)
    arch=x86_64
    sha256=75f64525711be935657a6b228d929c24bd9d1ab7d640ea374a8b913e5b5bac05
    ;;
  Linux/aarch64)
    arch=aarch64
    sha256=cae1a911eda9e898dbb90039436e9d53922b20afb1e3e4ae341f749eb62b7781
    ;;
  *)
    printf 'RTK installer supports Linux x86_64 and aarch64.\n' >&2
    exit 1
    ;;
esac

asset="rtk-${arch}-unknown-linux-musl.tar.gz"
temp_dir="$(mktemp -d)"
trap 'rm -rf -- "$temp_dir"' EXIT
curl --fail --silent --show-error --location --retry 2 \
  --output "$temp_dir/$asset" \
  "https://github.com/rtk-ai/rtk/releases/download/v$version/$asset"
printf '%s  %s\n' "$sha256" "$temp_dir/$asset" | sha256sum --check
tar -xzf "$temp_dir/$asset" -C "$temp_dir" rtk
mkdir -p "$repo_dir/.local/bin"
install -m 0755 "$temp_dir/rtk" "$repo_dir/.local/bin/rtk"
"$repo_dir/.local/bin/rtk" --version
