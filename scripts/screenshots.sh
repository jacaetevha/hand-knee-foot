#!/usr/bin/env bash
# Screenshot every screen of the app (sample games, the default theme) as JPGs.
#
#   scripts/screenshots.sh [output dir]     (default: screenshots/)
#
# Renders each screen to HTML with the snapshot tool (apps/dioxus/src/snapshots.rs), then
# photographs it with headless Firefox at the app's default window size, at 2x, and converts
# each PNG to a JPG with ImageMagick.
# (Brave's headless mode loads the page but never writes the screenshot, so Firefox it is.)
#
# Optional:
#   FIREFOX=<path to the firefox binary>   default: the macOS install location
#   MAGICK=<path to ImageMagick's magick>  default: magick on the PATH
#   SCREENSHOT_SIZE=<width>,<height>       default: 1180,820 (the app's default window)
#   SCREENSHOT_SCALE=<whole number>        default: 2
#   JPEG_QUALITY=<1-100>                   default: 85
set -euo pipefail
cd "$(dirname "$0")/.."

FIREFOX=${FIREFOX:-/Applications/Firefox.app/Contents/MacOS/firefox}
SIZE=${SCREENSHOT_SIZE:-1180,820}
SCALE=${SCREENSHOT_SCALE:-2}
MAGICK=${MAGICK:-magick}
QUALITY=${JPEG_QUALITY:-85}
OUT=${1:-screenshots}

die() { echo "screenshots: $*" >&2; exit 1; }

[[ -x $FIREFOX ]] || die "Firefox not found at \"$FIREFOX\" (set FIREFOX to its path)"
command -v cargo >/dev/null || die "cargo not found (install Rust from https://rustup.rs)"
command -v "$MAGICK" >/dev/null || die "ImageMagick's magick not found (brew install imagemagick, or set MAGICK)"
[[ $QUALITY =~ ^[0-9]+$ ]] && ((QUALITY >= 1 && QUALITY <= 100)) || die "JPEG_QUALITY must be 1-100"
[[ $SIZE =~ ^[0-9]+,[0-9]+$ ]] || die "SCREENSHOT_SIZE must look like 1180,820"
[[ $SCALE =~ ^[1-9]$ ]] || die "SCREENSHOT_SCALE must be a whole number from 1 to 9"

# Headless Firefox ignores device-pixel settings, so 2x is the page laid out at the window size
# and scaled up in a 2x window. (CSS zoom would be simpler, but Firefox then leaves some theme
# preview frames unpainted.)
VIEW_W=${SIZE%,*}
VIEW_H=${SIZE#*,}
WIDTH=$((VIEW_W * SCALE))
HEIGHT=$((VIEW_H * SCALE))
SCALE_CSS="html{width:${VIEW_W}px;height:${VIEW_H}px;overflow:hidden;transform:scale($SCALE);transform-origin:0 0}"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

echo "==> Rendering screens"
MELDFELT_SNAPSHOT_DIR="$WORK/html" cargo test -q -p meldfelt write_snapshots -- --ignored >/dev/null

# Each page gets its own throwaway profile, so a Firefox you have open is never touched.
shoot() {
  local page=$1 png=$2 profile=$WORK/profile-$3 pid
  mkdir -p "$profile"
  "$FIREFOX" --headless --no-remote --profile "$profile" --window-size="$WIDTH,$HEIGHT" \
    --screenshot "$png" "file://$page" >/dev/null 2>&1 &
  pid=$!
  for _ in $(seq 1 120); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.5
  done
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  [[ -s $png ]] || die "no screenshot for $(basename "$page")"
}

echo "==> Screenshots (${SIZE/,/x} at ${SCALE}x)"
n=0
for html in "$WORK"/html/*.html; do
  name=$(basename "$html" .html)
  page=$WORK/$name.html
  sed "s|<head>|<head><style>$SCALE_CSS</style>|" "$html" >"$page"
  shoot "$page" "$WORK/$name.png" "$n"
  "$MAGICK" "$WORK/$name.png" -strip -quality "$QUALITY" "$OUT/$name.jpg"
  echo "    $name.jpg"
  n=$((n + 1))
done
echo "Saved $n screenshots in $OUT"
