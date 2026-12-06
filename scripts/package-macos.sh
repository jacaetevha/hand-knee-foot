#!/usr/bin/env bash
# Build "Hand, Knee & Foot.app" (Apple Silicon + Intel) and a drag-to-Applications
# disk image in target/macos/.
#
#   scripts/package-macos.sh
#
# Optional:
#   SIGN_IDENTITY="Developer ID Application: …"  sign with that identity (else ad-hoc)
#   NOTARY_PROFILE=<profile>                      notarize and staple the dmg; the profile
#                                                 comes from `xcrun notarytool store-credentials`
set -euo pipefail
cd "$(dirname "$0")/.."

APP_NAME="Hand, Knee & Foot"
BIN=hand-knee-foot
BUNDLE_ID=org.wordsanddeeds.hand-knee-foot
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
OUT=target/macos

die() { echo "package-macos: $*" >&2; exit 1; }

[[ "$(uname)" == Darwin ]] || die "this builds a Mac app; run it on macOS"
for tool in rustup cargo rsvg-convert iconutil lipo hdiutil plutil codesign ditto; do
  command -v "$tool" >/dev/null || {
    [[ $tool == rustup || $tool == cargo ]] && die "$tool not found (install Rust from https://rustup.rs)"
    [[ $tool == rsvg-convert ]] && die "rsvg-convert not found (brew install librsvg)"
    die "$tool not found (install the Xcode command line tools: xcode-select --install)"
  }
done
installed=$(rustup target list --installed)
for target in "${TARGETS[@]}"; do
  grep -qx "$target" <<<"$installed" || die "Rust target $target missing (rustup target add $target)"
done
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/dioxus/Cargo.toml | head -n 1)
[[ -n $VERSION ]] || die "couldn't read the version from apps/dioxus/Cargo.toml"

echo "==> Building $VERSION for ${TARGETS[*]}"
for target in "${TARGETS[@]}"; do
  cargo build --release --locked -p hkf-dioxus --target "$target"
done

rm -rf "$OUT"
APP="$OUT/$APP_NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/$BIN" \
  "target/aarch64-apple-darwin/release/$BIN" "target/x86_64-apple-darwin/release/$BIN"

echo "==> Icon"
ICONSET="$OUT/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  rsvg-convert -w "$size" -h "$size" assets/icon/icon.svg -o "$ICONSET/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) assets/icon/icon.svg -o "$ICONSET/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUNDLE_ID@/$BUNDLE_ID/g" \
  apps/dioxus/macos/Info.plist.in >"$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

echo "==> Signing"
if [[ -n ${SIGN_IDENTITY:-} ]]; then
  codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY" "$APP"
else
  # Apple Silicon won't run unsigned code; ad-hoc is enough for this Mac.
  codesign --force -s - "$APP"
fi
codesign --verify --deep --strict "$APP"

echo "==> Disk image"
DMG="$OUT/Hand-Knee-Foot-$VERSION.dmg"
STAGE="$OUT/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"

if [[ -n ${NOTARY_PROFILE:-} ]]; then
  [[ -n ${SIGN_IDENTITY:-} ]] || die "NOTARY_PROFILE needs SIGN_IDENTITY too"
  echo "==> Notarizing (this can take a few minutes)"
  codesign --force --timestamp -s "$SIGN_IDENTITY" "$DMG"
  xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$DMG"
else
  cat <<'NOTE'
Note: this build isn't notarized. The first time you open it on a Mac, right-click
the app in Applications and choose Open (or run:
  xattr -dr com.apple.quarantine "/Applications/Hand, Knee & Foot.app").
NOTE
fi
echo "Built $DMG"
