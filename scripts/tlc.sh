#!/usr/bin/env bash
# Run TLC on one model for fast local iteration. GitHub Actions stays the
# source of record (scripts/ci-checks.py runs every spec/*.cfg with budgets).
#
#   scripts/tlc.sh <Model>                      # spec/<Model>.cfg
#   scripts/tlc.sh <Model> --config <path.cfg>  # e.g. spec/alternatives/<Model><Form>.cfg
#   scripts/tlc.sh <Model> -- <extra TLC args>  # e.g. -- -dumpTrace json trace.json
set -euo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
usage() { echo "Usage: tlc.sh <Model> [--config <file.cfg>] [-- <TLC args>]" >&2; exit 2; }
[[ $# -ge 1 && "$1" =~ ^[A-Za-z][A-Za-z0-9_]*$ ]] || usage
model=$1
shift
config="$repo_dir/spec/$model.cfg"
if [[ "${1:-}" == --config ]]; then
  [[ $# -ge 2 ]] || usage
  config="$(cd -- "$(dirname -- "$2")" && pwd)/$(basename -- "$2")"
  shift 2
fi
[[ "${1:-}" == -- ]] && shift
[[ -f "$repo_dir/spec/$model.tla" && -f "$config" ]] || { echo "Missing spec/$model.tla or $config" >&2; exit 2; }

jar="${DEKKI_TLA_JAR:-$repo_dir/.local/lib/tla2tools.jar}"
[[ -f "$jar" ]] || { echo "Install the TLA+ tools with bash scripts/install-tla.sh." >&2; exit 127; }
java="${DEKKI_JAVA:-java}"
# Keep the metadir out of /tmp: /tmp is a 512M tmpfs here and a full
# CardTable run has filled it. .local/ is ignored by git.
mkdir -p "$repo_dir/.local/tlc"
meta="$(mktemp -d "$repo_dir/.local/tlc/tmp.XXXXXX")"
trap 'rm -rf -- "$meta"' EXIT
cd "$repo_dir/spec"
# No exec here: exec would replace the shell and the EXIT trap above
# would never run, leaking the metadir on every run.
"$java" -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto -metadir "$meta" \
  -config "$config" "$@" "$model"
