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

# The brand blue in two forms. Orange is the same on both backgrounds.
MARK_LIGHT="#0A4C86"
MARK_DARK="#5AA9E6"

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

# The one file that switches by itself. Its media query is what does the work,
# so it has to survive intact.
strip_comments "$SRC/conexus-favicon.svg" > "$FAV/favicon.svg"
grep -q "prefers-color-scheme" "$FAV/favicon.svg" || {
  echo "favicon.svg lost its dark mode rule" >&2
  exit 1
}

# Flat versions, one colour baked in each, for the PNG and ICO files.
strip_dark_rule() {
  perl -0pe 's/\s*\@media \(prefers-color-scheme: dark\)\s*\{.*?\}\s*\}//s' "$1"
}
strip_dark_rule "$FAV/favicon.svg" > "$work/flat-light.svg"
if grep -q "prefers-color-scheme" "$work/flat-light.svg"; then
  echo "could not strip the dark mode rule for the flat renders" >&2
  exit 1
fi
to_dark "$work/flat-light.svg" > "$work/flat-dark.svg"
strip_links "$work/flat-light.svg" > "$work/flat-light-16.svg"
strip_links "$work/flat-dark.svg"  > "$work/flat-dark-16.svg"

for size in 48 32; do
  rsvg-convert -w "$size" -h "$size" "$work/flat-light.svg" -o "$FAV/favicon-light-$size.png"
  rsvg-convert -w "$size" -h "$size" "$work/flat-dark.svg"  -o "$FAV/favicon-dark-$size.png"
  say "favicon-light-$size.png and the dark pair"
done

# 16 pixels is too small for the orange links, so that size loses them.
rsvg-convert -w 16 -h 16 "$work/flat-light-16.svg" -o "$FAV/favicon-light-16.png"
rsvg-convert -w 16 -h 16 "$work/flat-dark-16.svg"  -o "$FAV/favicon-dark-16.png"
say "favicon-light-16.png and the dark pair, links dropped"

magick "$FAV/favicon-light-16.png" "$FAV/favicon-light-32.png" "$FAV/favicon-light-48.png" \
  "$FAV/favicon.ico"
say "favicon.ico, holding 16, 32 and 48"

# iOS paints black behind a transparent icon, so this one gets a solid white
# square with the mark inside about 80 percent of it.
rsvg-convert -w 144 -h 144 "$work/flat-light.svg" -o "$work/touch.png"
magick -size 180x180 xc:white "$work/touch.png" -gravity center -composite \
  -background white -alpha remove -alpha off "$FAV/apple-touch-icon.png"
say "apple-touch-icon.png, 180 square, white behind it"

for size in 192 512; do
  rsvg-convert -w "$size" -h "$size" "$work/flat-light.svg" -o "$FAV/icon-$size.png"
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
cp "$FAV/favicon-light-32.png" "$UI/favicon-light-32.png"
cp "$FAV/favicon-dark-32.png" "$UI/favicon-dark-32.png"
cp "$FAV/apple-touch-icon.png" "$UI/apple-touch-icon.png"
say "favicon.svg, favicon.ico, both 32 pixel PNG files, apple-touch-icon.png"

# ------------------------------------------------------------------ report
echo
echo "file sizes"
find "$LOGO" "$FAV" -type f | sort | while read -r f; do
  printf '  %7s  %s\n' "$(wc -c < "$f" | tr -d ' ')" "${f#"$ROOT"/}"
done
