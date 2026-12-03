#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../../.."
cargo test --locked -p dekki-game-hearts --test fixtures regenerate_hearts_fixtures -- --ignored
