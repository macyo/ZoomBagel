#!/usr/bin/env bash
# Build a pinned LGPL FFmpeg for ZoomBagel (Windows / Media Foundation).
# Does NOT enable GPL, nonfree, or version-3-only components. No libx264.
# Run under MSYS2 MinGW64 (CI: shell: msys2 {0}). Requires: make, nasm, gcc, git.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FFMPEG_TAG="${FFMPEG_TAG:-n7.1.1}"
FFMPEG_REPO="${FFMPEG_REPO:-https://github.com/FFmpeg/FFmpeg.git}"
VENDOR_DIR="windows-x86_64"
OUT_DIR="$ROOT/vendor/ffmpeg/$VENDOR_DIR"
SRC_DIR="$ROOT/vendor/ffmpeg/src-ffmpeg"
BUILD_DIR="$ROOT/vendor/ffmpeg/build-windows-x86_64"
PREFIX="$BUILD_DIR/prefix"

mkdir -p "$OUT_DIR" "$ROOT/vendor/ffmpeg"

# MSYS2 MinGW only — GHA also has Strawberry Perl and sometimes C:\mingw64,
# whose ar/gcc break the FFmpeg build (wrong ar, missing make).
export MSYSTEM=MINGW64
export PATH="/mingw64/bin:/usr/bin:/bin"

for cmd in git make gcc nasm; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Required command '$cmd' not found on MSYS2 PATH." >&2
    echo "PATH=$PATH" >&2
    exit 1
  fi
done

echo "git  -> $(command -v git)"
echo "make -> $(command -v make)"
echo "gcc  -> $(command -v gcc)"
echo "ar   -> $(command -v ar)"
echo "nasm -> $(command -v nasm)"

if [[ ! -d "$SRC_DIR/.git" ]]; then
  echo "Cloning FFmpeg $FFMPEG_TAG..."
  rm -rf "$SRC_DIR"
  git clone --depth 1 --branch "$FFMPEG_TAG" "$FFMPEG_REPO" "$SRC_DIR"
else
  echo "Updating FFmpeg checkout to $FFMPEG_TAG..."
  git -C "$SRC_DIR" fetch --depth 1 origin "refs/tags/${FFMPEG_TAG}:refs/tags/${FFMPEG_TAG}" 2>/dev/null || true
  git -C "$SRC_DIR" checkout -f "$FFMPEG_TAG"
fi

COMMIT="$(git -C "$SRC_DIR" rev-parse HEAD)"
echo "FFmpeg commit: $COMMIT"

rm -rf "$BUILD_DIR"
mkdir -p "$PREFIX"

# In-tree build: out-of-tree + MinGW make breaks on MSYS /d/... SRC_PATH includes.
cd "$SRC_DIR"
if [[ -f ffbuild/config.mak ]] || [[ -f config.mak ]]; then
  make distclean || true
fi

# Avoid --disable-everything: with n7.1.1 + h264 it can omit aom_film_grain.o
# and fail linking (undefined ff_aom_uninit_film_grain_params) on MinGW CI.
./configure \
  --prefix="$PREFIX" \
  --disable-autodetect \
  --disable-gpl \
  --disable-nonfree \
  --disable-version3 \
  --disable-doc \
  --disable-htmlpages \
  --disable-manpages \
  --disable-podpages \
  --disable-txtpages \
  --disable-ffplay \
  --disable-ffprobe \
  --disable-network \
  --disable-debug \
  --enable-ffmpeg \
  --enable-avcodec \
  --enable-avformat \
  --enable-avutil \
  --enable-swscale \
  --enable-swresample \
  --enable-mediafoundation \
  --enable-encoder=h264_mf,aac,rawvideo \
  --enable-decoder=rawvideo,aac,h264,pcm_s16le \
  --enable-muxer=mp4,ipod,null \
  --enable-demuxer=rawvideo,aac,mov,wav \
  --enable-protocol=file,pipe \
  --enable-filter=scale,setpts,aresample,anull,null,format \
  --enable-parser=h264,aac \
  --enable-bsf=aac_adtstoasc,extract_extradata

# Serial make: parallel ar has truncated object paths on polluted GHA PATHs.
make -j1
make install

BUILT="$PREFIX/bin/ffmpeg.exe"
if [[ ! -f "$BUILT" ]]; then
  BUILT="$PREFIX/bin/ffmpeg"
fi
cp -f "$BUILT" "$OUT_DIR/ffmpeg.exe"

# Ship MinGW runtime DLL beside ffmpeg.exe (required on machines without MSYS2 on PATH).
for dll in libwinpthread-1.dll; do
  for dir in /mingw64/bin /c/msys64/mingw64/bin; do
    if [[ -f "$dir/$dll" ]]; then
      cp -f "$dir/$dll" "$OUT_DIR/$dll"
      break
    fi
  done
done

if [[ -f "$SRC_DIR/COPYING.LGPLv2.1" ]]; then
  cp -f "$SRC_DIR/COPYING.LGPLv2.1" "$ROOT/vendor/ffmpeg/COPYING.LGPLv2.1"
fi

OUT_EXE="$OUT_DIR/ffmpeg.exe"
if command -v sha256sum >/dev/null 2>&1; then
  SHA="$(sha256sum "$OUT_EXE" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  SHA="$(shasum -a 256 "$OUT_EXE" | awk '{print $1}')"
else
  SHA="$(powershell.exe -NoProfile -Command "(Get-FileHash -Algorithm SHA256 '$OUT_EXE').Hash.ToLower()" | tr -d '\r')"
fi
VERSION_LINE="$("$OUT_EXE" -version 2>/dev/null | head -n 1 || true)"
BUILT_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

cat > "$OUT_DIR/BUILD_INFO.txt" <<EOF
ffmpeg_tag=$FFMPEG_TAG
ffmpeg_commit=$COMMIT
ffmpeg_repo=$FFMPEG_REPO
platform=windows
arch=x86_64
vendor_dir=$VENDOR_DIR
sha256=$SHA
built_at=$BUILT_AT
configure=--disable-gpl --disable-nonfree --disable-version3 --enable-mediafoundation --enable-encoder=h264_mf,aac,rawvideo (see scripts/build-ffmpeg-windows.sh)
version_line=$VERSION_LINE
EOF

echo "Wrote $OUT_EXE"
echo "SHA-256: $SHA"
"$OUT_EXE" -hide_banner -encoders 2>/dev/null | grep -E 'h264_mf|aac' || true
echo "Windows LGPL FFmpeg build OK."
