#!/usr/bin/env bash
# Build a pinned LGPL FFmpeg for ZoomBagel (macOS / VideoToolbox).
# Does NOT enable GPL, nonfree, or version-3-only components. No libx264.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FFMPEG_TAG="${FFMPEG_TAG:-n7.1.1}"
FFMPEG_REPO="${FFMPEG_REPO:-https://github.com/FFmpeg/FFmpeg.git}"
ARCH="$(uname -m)"
case "$ARCH" in
  arm64|aarch64) VENDOR_DIR="macos-arm64" ;;
  x86_64) VENDOR_DIR="macos-x86_64" ;;
  *)
    echo "Unsupported macOS arch: $ARCH" >&2
    exit 1
    ;;
esac

OUT_DIR="$ROOT/vendor/ffmpeg/$VENDOR_DIR"
SRC_DIR="$ROOT/vendor/ffmpeg/src-ffmpeg"
BUILD_DIR="$ROOT/vendor/ffmpeg/build-macos-$ARCH"
PREFIX="$BUILD_DIR/prefix"

mkdir -p "$OUT_DIR" "$ROOT/vendor/ffmpeg"

if [[ ! -d "$SRC_DIR/.git" ]]; then
  echo "Cloning FFmpeg ${FFMPEG_TAG}..."
  rm -rf "$SRC_DIR"
  git clone --depth 1 --branch "$FFMPEG_TAG" "$FFMPEG_REPO" "$SRC_DIR"
else
  echo "Updating FFmpeg checkout to ${FFMPEG_TAG}..."
  git -C "$SRC_DIR" fetch --depth 1 origin "refs/tags/$FFMPEG_TAG:refs/tags/$FFMPEG_TAG" || true
  git -C "$SRC_DIR" checkout -f "$FFMPEG_TAG"
fi

COMMIT="$(git -C "$SRC_DIR" rev-parse HEAD)"
echo "FFmpeg commit: $COMMIT"

rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR" "$PREFIX"
cd "$BUILD_DIR"

# Minimal LGPL build: rawvideo → mp4 + native aac + VideoToolbox H.264 + setpts/itsscale.
CONFIGURE_ARGS=(
  --prefix="$PREFIX"
  --disable-gpl
  --disable-nonfree
  --disable-version3
  --disable-autodetect
  --disable-doc
  --disable-htmlpages
  --disable-manpages
  --disable-podpages
  --disable-txtpages
  --disable-ffplay
  --disable-ffprobe
  --disable-network
  --disable-debug
  --enable-ffmpeg
  --enable-avcodec
  --enable-avformat
  --enable-avutil
  --enable-swscale
  --enable-swresample
  --enable-videotoolbox
  --enable-encoder=h264_videotoolbox,aac,rawvideo
  --enable-decoder=rawvideo,aac,h264,pcm_s16le
  --enable-muxer=mp4,ipod,null
  --enable-demuxer=rawvideo,aac,mov,wav
  --enable-protocol=file,pipe
  --enable-filter=scale,setpts,aresample,anull,null,format
  --enable-parser=h264,aac
  --enable-bsf=aac_adtstoasc,extract_extradata
)

echo "Configuring with:"
printf '  %q' "${CONFIGURE_ARGS[@]}"
echo

"$SRC_DIR/configure" "${CONFIGURE_ARGS[@]}"
NCPU="$(sysctl -n hw.ncpu 2>/dev/null || echo 4)"
make -j"$NCPU"
make install

cp "$PREFIX/bin/ffmpeg" "$OUT_DIR/ffmpeg"
chmod +x "$OUT_DIR/ffmpeg"

# Copy LGPL text for packaging notices.
if [[ -f "$SRC_DIR/COPYING.LGPLv2.1" ]]; then
  cp "$SRC_DIR/COPYING.LGPLv2.1" "$ROOT/vendor/ffmpeg/COPYING.LGPLv2.1"
fi

SHA256="$(shasum -a 256 "$OUT_DIR/ffmpeg" | awk '{print $1}')"
CONFIG_LINE="$("$OUT_DIR/ffmpeg" -version 2>/dev/null | head -n 1 || true)"

cat > "$OUT_DIR/BUILD_INFO.txt" <<EOF
ffmpeg_tag=$FFMPEG_TAG
ffmpeg_commit=$COMMIT
ffmpeg_repo=$FFMPEG_REPO
platform=macos
arch=$ARCH
vendor_dir=$VENDOR_DIR
sha256=$SHA256
built_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
configure=${CONFIGURE_ARGS[*]}
version_line=$CONFIG_LINE
EOF

echo "Wrote $OUT_DIR/ffmpeg"
echo "SHA-256: $SHA256"
echo "BUILD_INFO: $OUT_DIR/BUILD_INFO.txt"
"$OUT_DIR/ffmpeg" -hide_banner -encoders 2>/dev/null | grep -E 'h264_videotoolbox|aac' || {
  echo "ERROR: expected encoders missing from built ffmpeg" >&2
  exit 1
}
echo "macOS LGPL FFmpeg build OK."
