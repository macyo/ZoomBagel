# Third-party notices — ZoomBagel

This file is also copied into packaged app/installer resources.

## FFmpeg

ZoomBagel release packages include a binary build of **[FFmpeg](https://ffmpeg.org/)**
from the upstream tag **`n7.1.1`** (see `vendor/ffmpeg/PROVENANCE.md`).

- **Licence posture of this build:** configured with
  `--disable-gpl --disable-nonfree --disable-version3` so the intended licence
  surface is **LGPL 2.1 or later**. The LGPL text shipped with the FFmpeg sources
  (`COPYING.LGPLv2.1`) is included alongside this notice in the package resources
  when packaging succeeds.
- **Not included:** GPL components such as **libx264**, and any nonfree components.
- **Encoders used by ZoomBagel:**
  - macOS: `h264_videotoolbox` (Apple VideoToolbox) + native FFmpeg `aac`
  - Windows: `h264_mf` (Media Foundation) + native FFmpeg `aac`

Source code for the exact FFmpeg tag is available from
[github.com/FFmpeg/FFmpeg](https://github.com/FFmpeg/FFmpeg) at tag `n7.1.1`.
ZoomBagel’s configure flags and rebuild steps are documented in
[`docs/FFMPEG-DISTRIBUTION.md`](docs/FFMPEG-DISTRIBUTION.md) and
[`vendor/ffmpeg/PROVENANCE.md`](vendor/ffmpeg/PROVENANCE.md).

This notice is an attribution / redistribution aid, **not** legal advice and
**not** a claim that distribution has been cleared by counsel.

## Other Rust / system dependencies

ZoomBagel is written in Rust and links against crates listed in `Cargo.toml` /
`Cargo.lock`, plus OS frameworks (e.g. ScreenCaptureKit / AppKit on macOS,
Media Foundation / WASAPI-related APIs on Windows via dependencies). See each
crate’s licence as recorded on crates.io and in the dependency source trees.
