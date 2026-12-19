#!/usr/bin/env bash
# Build a Debian package (Ubuntu, Pop!_OS, Debian…) in target/linux/:
# the app, an app-menu entry with its icon, and the .meldfelt file type.
#
#   scripts/package-linux.sh
#
# Install it with:  sudo apt install ./target/linux/meldfelt_<version>_<arch>.deb
#
# Optional:
#   MAINTAINER="Name <email>"  the package's Maintainer field (else your git name and email)
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."

PKG=meldfelt
BIN=meldfelt
OUT=target/linux

die() { echo "package-linux: $*" >&2; exit 1; }

[[ "$(uname)" == Linux ]] || die "this builds a Debian package; run it on Linux"
for tool in cargo dpkg-deb dpkg-shlibdeps dpkg-architecture strip; do
  command -v "$tool" >/dev/null || {
    [[ $tool == cargo ]] && die "cargo not found (install Rust from https://rustup.rs)"
    [[ $tool == strip ]] && die "strip not found (sudo apt install binutils)"
    die "$tool not found (sudo apt install dpkg-dev)"
  }
done
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/dioxus/Cargo.toml | head -n 1)
[[ -n $VERSION ]] || die "couldn't read the version from apps/dioxus/Cargo.toml"
ARCH=$(dpkg-architecture -qDEB_HOST_ARCH)
if [[ -z ${MAINTAINER:-} ]]; then
  name=$(git config user.name || true)
  email=$(git config user.email || true)
  [[ -n $name && -n $email ]] || die "set MAINTAINER=\"Name <email>\" (or git's user.name and user.email)"
  MAINTAINER="$name <$email>"
fi

echo "==> Building $VERSION for $ARCH"
cargo build --release --locked -p meldfelt

rm -rf "$OUT"
ROOT="$OUT/root"
install -Dm755 "target/release/$BIN" "$ROOT/usr/bin/$BIN"
strip --strip-unneeded "$ROOT/usr/bin/$BIN"

# The icon: the SVG scales to every size; the PNG is for anything that
# doesn't draw SVGs.
install -Dm644 assets/icon/icon.svg "$ROOT/usr/share/icons/hicolor/scalable/apps/$PKG.svg"
install -Dm644 assets/icon/icon-512.png "$ROOT/usr/share/icons/hicolor/512x512/apps/$PKG.png"

# The window's app id is the binary's name ("meldfelt"), so the desktop file
# must be meldfelt.desktop for the dock to match the window to it.
install -d "$ROOT/usr/share/applications"
cat >"$ROOT/usr/share/applications/$PKG.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Meldfelt
GenericName=Card Game Scorer
Comment=Score Hand & Foot and Hand, Knee & Foot
Exec=$BIN %F
Icon=$PKG
Terminal=false
Categories=Game;CardGame;
Keywords=hand;foot;knee;canasta;cards;score;
MimeType=application/x-meldfelt;
StartupWMClass=$BIN
EOF

# .meldfelt game files (globs are case-insensitive, like the app's import).
install -d "$ROOT/usr/share/mime/packages"
cat >"$ROOT/usr/share/mime/packages/$PKG.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-meldfelt">
    <comment>Meldfelt game</comment>
    <sub-class-of type="application/json"/>
    <icon name="meldfelt"/>
    <glob pattern="*.meldfelt"/>
  </mime-type>
</mime-info>
EOF

if command -v desktop-file-validate >/dev/null; then
  desktop-file-validate "$ROOT/usr/share/applications/$PKG.desktop"
fi

echo "==> Dependencies"
# dpkg-shlibdeps names the packages that hold the libraries the binary links
# (the webview, GTK…), as this system's release calls them. It needs a
# debian/control to read, so give it a minimal one in a scratch folder.
SHLIBS="$OUT/shlibs"
mkdir -p "$SHLIBS/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$PKG" "$PKG" >"$SHLIBS/debian/control"
DEPENDS=$(cd "$SHLIBS" && dpkg-shlibdeps -O "../root/usr/bin/$BIN" 2>/dev/null |
  sed -n 's/^shlibs:Depends=//p')
rm -rf "$SHLIBS"
[[ -n $DEPENDS ]] || die "dpkg-shlibdeps found no dependencies"
echo "$DEPENDS"

install -d "$ROOT/DEBIAN"
SIZE=$(du -sk --exclude=DEBIAN "$ROOT" | cut -f1)
cat >"$ROOT/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Maintainer: $MAINTAINER
Installed-Size: $SIZE
Depends: $DEPENDS
Section: games
Priority: optional
Description: Scorer for Hand & Foot and Hand, Knee & Foot
 Meldfelt scores every book and round of the card games Hand & Foot and
 Hand, Knee & Foot, keeps the standings, history and player stats, and
 sends games to other players as .meldfelt files.
EOF

echo "==> Package"
DEB="$OUT/${PKG}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$ROOT" "$DEB" >/dev/null
rm -rf "$ROOT"
echo "Built $DEB"
echo "Install it with:  sudo apt install ./$DEB"
