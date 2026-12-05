#!/usr/bin/env bash
# Build ZoomBagel .app + .dmg with cargo-packager (bundled LGPL FFmpeg).
# Output is not Developer ID signed or notarized; macOS may display a security warning.
# Requires: rustup, cargo-packager 0.11.8, vendor FFmpeg from scripts/build-ffmpeg-macos.sh
set -euo pipefail
cd "$(dirname "$0")/.."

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
  arm64|aarch64) ARCH_LABEL="aarch64" ;;
  x86_64) ARCH_LABEL="x86_64" ;;
  *) ARCH_LABEL="$ARCH" ;;
esac

mkdir -p dist
rm -rf dist/ZoomBagel.app dist/*.dmg dist/ZoomBagel.app.zip

# 1) Build the .app only — do NOT create the DMG yet. Signing must happen before
# the disk image is frozen (v0.1.0 shipped a DMG with a pre-sign linker identity).
cargo packager --release --formats app

APP="$(find dist -maxdepth 2 -type d -name 'ZoomBagel.app' | head -n 1 || true)"
if [[ -z "$APP" ]]; then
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

# 2) Stable ad-hoc identity so Screen Recording TCC / Gatekeeper path is consistent.
# Not a Developer ID / notarized signature — see docs/SIGNING.md.
codesign --force --sign - --identifier com.macyo.zoombagel.ffmpeg "$FF"
codesign --force --deep --sign - --identifier com.macyo.zoombagel "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

# 3) Private-tester readme inside the volume
STAGE="$(mktemp -d /tmp/zoombagel-dmg-stage-XXXX)"
cp -R "$APP" "$STAGE/ZoomBagel.app"
cat > "$STAGE/HOW-TO-OPEN.txt" <<'EOF'
ZoomBagel — private test build (Apple Silicon / arm64)

This build is NOT Developer ID signed or notarized. macOS Gatekeeper will warn.

To open on a test Mac:
1. Open the DMG and drag ZoomBagel.app to Applications (or run from the DMG).
2. If macOS says it "can't be opened", clear quarantine in Terminal:

   xattr -cr /Applications/ZoomBagel.app

   Then right-click ZoomBagel → Open → Open.
3. Grant Camera, Microphone, and Screen Recording when prompted.
   System Settings → Privacy & Security → Screen & System Audio Recording
   → enable ZoomBagel (toggle off/on after updates if capture fails).

Needs an Apple Silicon Mac (M1/M2/M3/M4). Intel Macs need a separate x86_64 build.
EOF

DMG="dist/ZoomBagel_${VERSION}_${ARCH_LABEL}.dmg"
rm -f "$DMG"
hdiutil create \
  -volname "ZoomBagel" \
  -srcfolder "$STAGE" \
  -ov \
  -format UDZO \
  "$DMG"
rm -rf "$STAGE"

# Also ship a zip of the signed .app for testers who prefer it.
ditto -c -k --sequesterRsrc --keepParent "$APP" "dist/ZoomBagel.app.zip"

echo "----"
echo "Signed app: $APP"
codesign -dv --verbose=2 "$APP" 2>&1 | rg 'Identifier|Signature|Flags|Info.plist|Sealed' || true
echo "DMG: $DMG"
echo "ZIP: dist/ZoomBagel.app.zip"
shasum -a 256 "$DMG" "dist/ZoomBagel.app.zip" | tee dist/SHA256SUMS-macos.txt
echo "Artifacts under ./dist — not Developer ID signed or notarized. See docs/SIGNING.md."
