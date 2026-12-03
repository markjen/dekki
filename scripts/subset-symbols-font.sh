#!/usr/bin/env bash
# Regenerates the bundled symbol-font subset for #443.
#
# Source: Noto Sans Symbols 2 (SIL OFL 1.1), upstream at
# https://github.com/google/fonts/tree/main/ofl/notosanssymbols2
# (NotoSansSymbols2-Regular.ttf + OFL.txt).
#
# The subset keeps only the glyphs the bundled Roboto lacks that Dekki
# renders as text: suit glyphs (U+2660-2667), the card-back mark
# (U+1F0A0), and ▶ ★ ✓ ✕. Everything else stays in Roboto; the theme
# lists this family in fontFamilyFallback only (see DekkiTheme).
#
# Requires: python3 with fontTools (`pip install fonttools`).
# Output: app/assets/fonts/NotoSansSymbols2-Regular.ttf (~4 KB).
# Also refresh app/assets/fonts/NotoSansSymbols2_LICENSE.txt from the
# upstream OFL.txt when the source font changes.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
UNICODES="U+25B6,U+2605,U+2660-2667,U+2713,U+2715,U+1F0A0"
SOURCE_URL="https://github.com/google/fonts/raw/main/ofl/notosanssymbols2/NotoSansSymbols2-Regular.ttf"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -sSL --max-time 120 -o "$tmp/NotoSansSymbols2-Regular.ttf" "$SOURCE_URL"
python3 -m fontTools.subset "$tmp/NotoSansSymbols2-Regular.ttf" \
  --output-file="$REPO_ROOT/app/assets/fonts/NotoSansSymbols2-Regular.ttf" \
  --unicodes="$UNICODES" \
  --layout-features='' \
  --no-hinting \
  --desubroutinize \
  --name-IDs='*'
echo "Wrote app/assets/fonts/NotoSansSymbols2-Regular.ttf"
REPO_ROOT="$REPO_ROOT" python3 - <<'EOF'
import os
from fontTools.ttLib import TTFont
f = TTFont(os.environ['REPO_ROOT'] + '/app/assets/fonts/NotoSansSymbols2-Regular.ttf')
print('family:', f['name'].getDebugName(1))
print('cmap:', sorted(hex(c) for c in f.getBestCmap()))
EOF
