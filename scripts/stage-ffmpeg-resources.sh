#!/usr/bin/env bash
# Stage host-arch FFmpeg + notices into packaging/bundle for cargo-packager.
# macOS layout under Contents/Resources: bin/ffmpeg + notice files.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ARCH="$(uname -m)"
case "$ARCH" in
  arm64|aarch64) VENDOR="macos-arm64" ;;
  x86_64) VENDOR="macos-x86_64" ;;
  *)
    echo "Unsupported arch: $ARCH" >&2
    exit 1
    ;;
esac

SRC="$ROOT/vendor/ffmpeg/$VENDOR/ffmpeg"
BUNDLE="$ROOT/packaging/bundle"
if [[ ! -f "$SRC" ]]; then
  echo "Missing bundled FFmpeg at $SRC" >&2
  echo "Run: ./scripts/build-ffmpeg-macos.sh" >&2
  exit 1
fi

rm -rf "$BUNDLE"
mkdir -p "$BUNDLE/bin"
cp "$SRC" "$BUNDLE/bin/ffmpeg"
chmod +x "$BUNDLE/bin/ffmpeg"

if [[ -f "$ROOT/THIRD_PARTY_NOTICES.md" ]]; then
  cp "$ROOT/THIRD_PARTY_NOTICES.md" "$BUNDLE/THIRD_PARTY_NOTICES.md"
fi
if [[ -f "$ROOT/vendor/ffmpeg/COPYING.LGPLv2.1" ]]; then
  cp "$ROOT/vendor/ffmpeg/COPYING.LGPLv2.1" "$BUNDLE/COPYING.LGPLv2.1"
elif [[ -f "$ROOT/vendor/ffmpeg/src-ffmpeg/COPYING.LGPLv2.1" ]]; then
  cp "$ROOT/vendor/ffmpeg/src-ffmpeg/COPYING.LGPLv2.1" "$BUNDLE/COPYING.LGPLv2.1"
else
  echo "WARNING: COPYING.LGPLv2.1 not found; package will lack FFmpeg licence text" >&2
fi

echo "Staged $BUNDLE/bin/ffmpeg"
