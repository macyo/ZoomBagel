# FFmpeg distribution (ZoomBagel)

Engineering approach for shipping a **self-contained** ZoomBagel with a pinned
**LGPL** FFmpeg build. **This is not a lawyer sign-off.**

## Goals

- End users do **not** install FFmpeg separately for release packages.
- Prefer a bundled binary under app resources; `PATH` is a **developer fallback** only.
- Avoid GPL components (notably **libx264**) and nonfree components.

## Codec matrix

| Platform | Container | Video encode | Audio | Forbidden fallback |
|----------|-----------|--------------|-------|--------------------|
| macOS | mp4 | `h264_videotoolbox` | `aac` (native) | `libx264` |
| Windows | mp4 | `h264_mf` | `aac` (native) | `libx264` |

If the resolved FFmpeg binary lacks the platform encoder, ZoomBagel fails with a
clear product error (no silent software H.264 fallback).

## Binary locations (runtime)

| Platform | Path |
|----------|------|
| macOS `.app` | `Contents/Resources/bin/ffmpeg` |
| Windows install | `<install_dir>/resources/bin/ffmpeg.exe` |

Resolver: `src/record/ffmpeg.rs` → `ffmpeg_path()`.

## How we build

1. Clone upstream `https://github.com/FFmpeg/FFmpeg.git` tag **`n7.1.1`**.
2. Configure with `--disable-gpl --disable-nonfree --disable-version3` plus the
   minimal demux/mux/filter/encoder set in:
   - `scripts/build-ffmpeg-macos.sh` (VideoToolbox)
   - `scripts/build-ffmpeg-windows.ps1` (Media Foundation)
3. Install the resulting binary under `vendor/ffmpeg/<platform-arch>/` (gitignored).
4. Package scripts stage into `packaging/bundle/` and cargo-packager embeds it.

Provenance template: `vendor/ffmpeg/PROVENANCE.md`. Each build writes
`BUILD_INFO.txt` (tag, commit SHA, configure line, SHA-256).

## Corresponding source offer (engineering)

Anyone can rebuild the same shape of binary by:

1. Checking out FFmpeg tag `n7.1.1`
2. Running the platform script above
3. Comparing SHA-256 to `BUILD_INFO.txt` / release notes when published

ZoomBagel’s application source (including these scripts and configure flags) is
in this repository. Upstream FFmpeg source remains at the pinned tag.

## Remaining legal-review assumptions

Treat these as **open** until counsel reviews:

- **Static vs shared linking** of libav\* into a single `ffmpeg` CLI vs dynamic
  libraries, and how that interacts with LGPL obligations in your jurisdiction.
- **Trademark** use of the name “FFmpeg” in marketing vs factual attribution.
- **Patent / codec** risk around H.264 even when using OS encoders (VideoToolbox /
  Media Foundation) rather than libx264.
- **Jurisdiction-specific** distribution duties (source offer mechanics, written
  offers, retention period).
- Whether **shipping only the `ffmpeg` CLI** (subprocess) vs linking libraries
  changes obligations for this product.

Do **not** claim the distribution is legally cleared based on this document alone.

## Packaging / CI

- `scripts/package-macos.sh` / `scripts/package-windows.ps1` **fail** if the vendor
  binary is missing and assert the staged path after packaging (macOS also checks
  the `.app` tree and executable bit).
- Release workflow builds FFmpeg from the pinned scripts on macOS/Windows runners
  (no opaque third-party FFmpeg zip downloads).
