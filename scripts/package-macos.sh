#!/usr/bin/env bash
# Build ZoomBagel .app + .dmg with cargo-packager (bundled LGPL FFmpeg).
# Default builds use ad-hoc signing. For --notarize see docs/SIGNING.md.
# Requires: rustup, cargo-packager 0.11.8, vendor FFmpeg from scripts/build-ffmpeg-macos.sh
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-}" in
  "") SIGNER=- ;;
  --notarize)
    SIGNER="${MACOS_CODESIGN_IDENTITY:?Set a Developer ID Application identity}"
    PROFILE="${NOTARY_PROFILE:?Set a notarytool Keychain profile}"
    [[ "$SIGNER" != - ]] || exit 1
    ;;
  *) echo "Usage: $0 [--notarize]" >&2; exit 2 ;;
esac

DMGBUILD="${DMGBUILD:-target/dmg-tools/bin/dmgbuild}"
if [[ ! -x "$DMGBUILD" ]]; then
  echo "Install dmgbuild per docs/SIGNING.md before packaging." >&2
  exit 1
fi

if ! command -v cargo-packager >/dev/null 2>&1 && ! cargo packager --help >/dev/null 2>&1; then
  echo "Install cargo-packager first: cargo install cargo-packager --version 0.11.8 --locked" >&2
  exit 1
fi

./scripts/stage-ffmpeg-resources.sh

VERSION="$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' Cargo.toml)"
if [[ -z "$VERSION" ]]; then
  echo "ERROR: could not read package version from Cargo.toml" >&2
  exit 1
fi
ARCH="$(uname -m)"
case "$ARCH" in
  arm64|aarch64) ARCH_LABEL="aarch64"; PLATFORM="Apple Silicon Macs" ;;
  x86_64) ARCH_LABEL="x86_64"; PLATFORM="Intel Macs" ;;
  *) ARCH_LABEL="$ARCH"; PLATFORM="$ARCH Macs" ;;
esac

mkdir -p dist
rm -rf dist/ZoomBagel.app

# 1) Build the .app only — do NOT create the DMG yet. Signing must happen before
# the disk image is frozen (v0.1.0 shipped a DMG with a pre-sign linker identity).
cargo packager --release --formats app

APP=dist/ZoomBagel.app
if [[ ! -d "$APP" ]]; then
  echo "ERROR: ZoomBagel.app not found under dist/" >&2
  exit 1
fi
FF="$APP/Contents/Resources/bin/ffmpeg"
if [[ ! -f "$FF" ]]; then
  echo "ERROR: bundled FFmpeg missing at $FF" >&2
  exit 1
fi
chmod +x "$FF"
if [[ ! -x "$FF" ]]; then
  echo "ERROR: bundled FFmpeg is not executable: $FF" >&2
  exit 1
fi
echo "Verified bundled FFmpeg: $FF"
"$FF" -hide_banner -encoders 2>/dev/null | grep -q h264_videotoolbox || {
  echo "ERROR: bundled FFmpeg lacks h264_videotoolbox" >&2
  exit 1
}

# Match the running app icon and the Finder/Dock icon.
cp assets/icon.icns "$APP/Contents/Resources/ZoomBagel.icns"
plutil -replace CFBundleIconFile -string ZoomBagel "$APP/Contents/Info.plist"

WORK="$(mktemp -d dist/.macos-XXXXXX)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/volume"
mkdir "$STAGE"
if [[ "$SIGNER" == - ]]; then
  STATUS="Local test build • Ad-hoc signed"
  DMG="dist/ZoomBagel_${VERSION}_${ARCH_LABEL}.dmg"
  codesign --force --sign - --identifier com.macyo.zoombagel.ffmpeg "$FF"
  codesign --force --sign - --identifier com.macyo.zoombagel "$APP"
else
  STATUS="Private test build • Signed with Developer ID • Notarized by Apple"
  DMG="dist/ZoomBagel_${VERSION}_${ARCH_LABEL}_notarized.dmg"
  SIGN=(codesign --force --timestamp --options runtime --sign "$SIGNER")
  "${SIGN[@]}" --identifier com.macyo.zoombagel.ffmpeg "$FF"
  "${SIGN[@]}" --identifier com.macyo.zoombagel --entitlements assets/macos/entitlements.plist "$APP"
fi
codesign --verify --deep --strict --verbose=2 "$APP"

ditto "$APP" "$STAGE/ZoomBagel.app"
touch "$STAGE/.zoombagel-installer"
swift packaging/dmg-background.swift "$STAGE"
{
  printf 'ZoomBagel %s for %s\n%s\n\n' "$VERSION" "$PLATFORM" "$STATUS"
  cat packaging/macos-readme.txt
} > "$STAGE/Read Me.txt"

IMAGE="$WORK/ZoomBagel.dmg"
"$DMGBUILD" -s packaging/dmg-settings.py -D "stage=$STAGE" \
  "ZoomBagel $VERSION" "$IMAGE"
if [[ "$SIGNER" != - ]]; then
  codesign --timestamp --sign "$SIGNER" --identifier com.macyo.zoombagel.dmg "$IMAGE"
  xcrun notarytool submit "$IMAGE" --keychain-profile "$PROFILE" --wait
  xcrun stapler staple "$IMAGE"
  xcrun stapler validate "$IMAGE"
  spctl --assess --type open --context context:primary-signature -vv "$IMAGE"
  spctl --assess --type execute -vv "$APP"
  codesign --verify --strict "$IMAGE"
fi
mv "$IMAGE" "$DMG"
if [[ "$SIGNER" == - ]]; then
  ditto -c -k --sequesterRsrc --keepParent "$APP" "$WORK/ZoomBagel.app.zip"
  mv "$WORK/ZoomBagel.app.zip" dist/ZoomBagel.app.zip
  shasum -a 256 "$DMG" dist/ZoomBagel.app.zip | tee dist/SHA256SUMS-macos.txt
else
  shasum -a 256 "$DMG" | tee "$DMG.sha256"
fi
