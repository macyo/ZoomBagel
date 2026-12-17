# ZoomBagel

> Project status and release constraints: see [PROJECT-BRIEF.md](PROJECT-BRIEF.md).

**ZoomBagel** is a free, local-first screen recorder with a circular webcam bubble. Capture your screen or a window, overlay a draggable webcam preview, and export an H.264 MP4 with microphone audio — on your machine, without an account or cloud upload from the app.

Source: [github.com/macyo/ZoomBagel](https://github.com/macyo/ZoomBagel)

## Features

- Circular, draggable webcam preview (ring color / thickness / size)
- Full-screen or single-window capture
- Webcam burned into the exported video
- Microphone audio in the MP4
- Low / Medium / High quality presets
- Save folder picker (defaults to `Movies/ZoomBagel` on macOS, `Videos/ZoomBagel` on Windows)

## Local-first

ZoomBagel records and encodes on your computer. The application does not require a ZoomBagel account and does not upload recordings to a ZoomBagel service. OS permission prompts (camera, microphone, screen recording) are expected and documented in [docs/SECURITY-AND-PRIVACY.md](docs/SECURITY-AND-PRIVACY.md).

## Prerequisites

### Rust

Install from [rustup.rs](https://rustup.rs).

### FFmpeg (bundled in packages; PATH fallback for developers)

Release packages ship a pinned **LGPL** FFmpeg build (tag `n7.1.1`) under app resources. Encoding uses OS hardware encoders only:

| Platform | Video | Audio |
|----------|-------|-------|
| macOS | `h264_videotoolbox` | `aac` |
| Windows | `h264_mf` | `aac` |

**No `libx264`.** See [docs/FFMPEG-DISTRIBUTION.md](docs/FFMPEG-DISTRIBUTION.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

When running from source (`cargo run`) without a packaged Resources tree, ZoomBagel falls back to `ffmpeg` on your `PATH` so local development still works:

```bash
# macOS (Homebrew) — developers only
brew install ffmpeg
```

```powershell
# Windows (winget) — developers only
winget install --id Gyan.FFmpeg -e
```

To produce the vendored binary used by packaging:

```bash
./scripts/build-ffmpeg-macos.sh   # or .\scripts\build-ffmpeg-windows.ps1
```

### Platform notes

- **macOS:** Xcode Command Line Tools (`xcode-select --install`). Grant camera, microphone, and screen-recording permission when prompted.
- **Windows:** MSVC Build Tools for native crates; see `run.ps1`. Grant camera and microphone privacy access.

## Build from source

```bash
git clone https://github.com/macyo/ZoomBagel.git
cd ZoomBagel
cargo run --release
```

Windows PowerShell helper:

```powershell
.\run.ps1
```

## Versioning and releases

- [Windows Store release](https://apps.microsoft.com/detail/9PHNHJ6Q0S36) · [Platform differences](https://github.com/macyo/ZoomBagel/issues?q=is%3Aissue+is%3Aopen+label%3Aparity)
- Cargo and the Microsoft Store have independent version numbers.
- Maintainer checklist: [docs/RELEASING.md](docs/RELEASING.md).
- Signing / notarization status: [docs/SIGNING.md](docs/SIGNING.md) (credentials are **not** configured in CI yet; packages are **not Developer ID signed or notarized** — macOS may display a security warning; any ad-hoc signature is not a public trust signature).

## Project layout

```
src/
  main.rs              App entry
  app.rs               Control panel UI
  bubble.rs            Webcam bubble viewport
  settings.rs          Persisted prefs + quality presets
  capture/             Screen, camera, microphone
  record/              Pipeline, compose, FFmpeg encode
docs/                  Releasing, security, signing
scripts/               Packaging helpers
```

## License

[MIT](LICENSE)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports: [SECURITY.md](SECURITY.md).
