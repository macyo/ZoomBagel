# FFmpeg provenance (ZoomBagel)

ZoomBagel ships a **self-built LGPL** FFmpeg binary with release packages. Binaries are **not** committed to git; they are produced by the pinned scripts below and copied into the installer/app bundle at package time.

This document is an engineering compliance *approach*, not a lawyer sign-off. See [docs/FFMPEG-DISTRIBUTION.md](../../docs/FFMPEG-DISTRIBUTION.md).

## Pinned source

| Field | Value |
|-------|-------|
| Upstream | https://github.com/FFmpeg/FFmpeg.git |
| Tag | `n7.1.1` |
| Licence posture | `--disable-gpl --disable-nonfree --disable-version3` (LGPL 2.1+) |
| Forbidden | `libx264`, GPL components, nonfree components |

Exact commit SHA is recorded by the build script into each platform’s `BUILD_INFO.txt`.

## Layout (gitignored binaries)

```
vendor/ffmpeg/
  PROVENANCE.md                 # this file (tracked)
  COPYING.LGPLv2.1              # copied from FFmpeg tree after build (tracked once present)
  macos-arm64/
    ffmpeg                      # gitignored
    BUILD_INFO.txt              # produced by build (may be local-only)
  macos-x86_64/
    ffmpeg
    BUILD_INFO.txt
  windows-x86_64/
    ffmpeg.exe
    BUILD_INFO.txt
  src-ffmpeg/                   # gitignored clone
  build-*/                      # gitignored build trees
```

## Expected configure flags (shape)

Scripts are the source of truth. Shared intent:

- `--disable-gpl --disable-nonfree --disable-version3 --disable-autodetect`
- `--enable-ffmpeg --disable-ffplay --disable-ffprobe`
- macOS: `--enable-videotoolbox` + encoder `h264_videotoolbox`
- Windows: `--enable-mediafoundation` + encoder `h264_mf`
- Native `aac`, `rawvideo`, `mp4` mux, `file`/`pipe` protocols, `setpts` / scale filters

## Build

```bash
# macOS (host arch)
./scripts/build-ffmpeg-macos.sh
```

```powershell
# Windows (MSYS2 MinGW64 recommended)
.\scripts\build-ffmpeg-windows.ps1
```

## Verify SHA-256

After building:

```bash
shasum -a 256 vendor/ffmpeg/macos-$(uname -m | sed 's/aarch64/arm64/')/ffmpeg
# compare to sha256= line in BUILD_INFO.txt
```

```powershell
Get-FileHash -Algorithm SHA256 vendor\ffmpeg\windows-x86_64\ffmpeg.exe
```

Release CI should build from these scripts (or cache artifacts keyed by tag + configure hash), never download opaque third-party FFmpeg zips.
