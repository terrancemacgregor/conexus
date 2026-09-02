#!/usr/bin/env bash
#
# Build every design asset from the two hand made files in
# docs/design/assets/source/.
#
#   source/conexus-logo.svg      the logo master
#   source/conexus-favicon.svg   the favicon master, drawn for small sizes
#
# Everything in docs/design/assets/logo/ and docs/design/assets/favicon/ is
# output. Do not edit those files. This script deletes and rewrites them.
#
# It also refreshes the copies that the Rust binary embeds, under src/ui/.
#
# Run it after any change to a source file:
#
#     ./scripts/build-design-assets.sh
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/docs/design/assets/source"
LOGO="$ROOT/docs/design/assets/logo"
FAV="$ROOT/docs/design/assets/favicon"
UI="$ROOT/src/ui"

# The brand blue on a light background, and white on a dark one. A tab strip
# in dark mode is nearly black, and any blue on it goes grey and muddy at 16
# pixels. White reads at any size. Orange is the same on both backgrounds.
MARK_LIGHT="#0A4C86"
MARK_DARK="#FFFFFF"

for tool in rsvg-convert magick perl; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "missing tool: $tool" >&2
    echo "install with: brew install librsvg imagemagick" >&2
    exit 1
  }
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

rm -rf "$LOGO" "$FAV"
mkdir -p "$LOGO" "$FAV"

# Drop the explaining comments. They belong in the source, not in a file the
# browser downloads on every visit.
strip_comments() { perl -0pe 's/<!--.*?-->\n?\s*//gs' "$1"; }

# Drop the orange links. Used for the 16 pixel icon, where they turn to mush.
strip_links() { perl -0pe 's/<g class="link".*?<\/g>\n\n?//s' "$1"; }

# Swap the brand blue for the version that reads on a dark background.
to_dark() { sed "s/$MARK_LIGHT/$MARK_DARK/g" "$1"; }

say() { printf '  %s\n' "$1"; }

# ---------------------------------------------------------------- the logo
echo "logo"

strip_comments "$SRC/conexus-logo.svg" > "$LOGO/conexus-logo.svg"
to_dark "$LOGO/conexus-logo.svg" > "$LOGO/conexus-logo-dark.svg"

for size in 512 256 128; do
  rsvg-convert -w "$size" -h "$size" "$LOGO/conexus-logo.svg" \
    -o "$LOGO/conexus-logo-$size.png"
  rsvg-convert -w "$size" -h "$size" "$LOGO/conexus-logo-dark.svg" \
    -o "$LOGO/conexus-logo-dark-$size.png"
  say "conexus-logo-$size.png and the dark pair"
done

# ------------------------------------------------------------- the favicon
echo "favicon"

# One icon for every background. The mark is white on a solid brand blue tile,
# so there is no light and dark pair to pick between and nothing for a browser
# theme to wash out.
strip_comments "$SRC/conexus-favicon.svg" > "$FAV/favicon.svg"
grep -q "prefers-color-scheme" "$FAV/favicon.svg" && {
  echo "the favicon must not depend on a colour scheme rule" >&2
  exit 1
}

strip_links "$FAV/favicon.svg" > "$work/favicon-16.svg"

for size in 48 32; do
  rsvg-convert -w "$size" -h "$size" "$FAV/favicon.svg" -o "$FAV/favicon-$size.png"
  say "favicon-$size.png"
done

# 16 pixels is too small for the orange links, so that size loses them.
rsvg-convert -w 16 -h 16 "$work/favicon-16.svg" -o "$FAV/favicon-16.png"
say "favicon-16.png, links dropped"

magick "$FAV/favicon-16.png" "$FAV/favicon-32.png" "$FAV/favicon-48.png" \
  "$FAV/favicon.ico"
say "favicon.ico, holding 16, 32 and 48"

# The tile carries its own background, so nothing has to be painted behind it.
rsvg-convert -w 180 -h 180 "$FAV/favicon.svg" -o "$FAV/apple-touch-icon.png"
say "apple-touch-icon.png, 180 square"

for size in 192 512; do
  rsvg-convert -w "$size" -h "$size" "$FAV/favicon.svg" -o "$FAV/icon-$size.png"
  say "icon-$size.png"
done

# ------------------------------------------------- what the binary embeds
echo "src/ui"

# The header logo. Rendered tall, trimmed to the ink, then set to 256 high,
# which is well over the 22 pixels the page shows it at.
rsvg-convert -h 1024 "$LOGO/conexus-logo.svg" -o "$work/logo-big.png"
magick "$work/logo-big.png" -trim +repage -resize x256 "$UI/conexus.png"
say "conexus.png ($(magick identify -format '%wx%h' "$UI/conexus.png"))"

cp "$FAV/favicon.svg" "$UI/favicon.svg"
cp "$FAV/favicon.ico" "$UI/favicon.ico"
cp "$FAV/favicon-32.png" "$UI/favicon-32.png"
cp "$FAV/apple-touch-icon.png" "$UI/apple-touch-icon.png"
rm -f "$UI/favicon-light-32.png" "$UI/favicon-dark-32.png"
say "favicon.svg, favicon.ico, favicon-32.png, apple-touch-icon.png"

# ------------------------------------------------------------------ report
echo
echo "file sizes"
find "$LOGO" "$FAV" -type f | sort | while read -r f; do
  printf '  %7s  %s\n' "$(wc -c < "$f" | tr -d ' ')" "${f#"$ROOT"/}"
done
