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

mkdir -p dist
cargo packager --release --formats app,dmg

# Assert bundled FFmpeg landed inside the .app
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
if [[ ! -x "$FF" ]]; then
  echo "ERROR: bundled FFmpeg is not executable: $FF" >&2
  exit 1
fi
echo "Verified bundled FFmpeg: $FF"
"$FF" -hide_banner -encoders 2>/dev/null | grep -q h264_videotoolbox || {
  echo "ERROR: bundled FFmpeg lacks h264_videotoolbox" >&2
  exit 1
}

# Stable ad-hoc identity so Screen Recording TCC sticks across rebuilds of the
# same bundle id (linker-signed binaries use a changing CDHash / short id).
# Not a Developer ID / notarized signature — see docs/SIGNING.md.
codesign --force --deep --sign - --identifier com.macyo.zoombagel "$APP"
codesign --verify --verbose=2 "$APP" 2>&1 | head -n 5 || true

echo "Artifacts under ./dist — not Developer ID signed or notarized. See docs/SIGNING.md."
