# ZoomBagel

Cross-platform Loom-style screen recorder: capture your screen or a window, overlay a circular webcam bubble with a customizable ring, and export an H.264 MP4 with microphone audio.

## What you get

- Circular, draggable webcam preview with ring color / thickness / size controls
- Full screen or single-window capture
- Webcam burned into the exported video
- Microphone audio in the MP4
- Low / Medium / High quality presets
- Choose a save folder (defaults to `Videos/ZoomBagel` on Windows, `Movies/ZoomBagel` on macOS)

## Prerequisites

### 1. Rust

Install from [rustup.rs](https://rustup.rs) (Windows installer: `rustup-init.exe`), or:

```powershell
winget install --id Rustlang.Rustup -e
```

Close and reopen your terminal, then verify:

```powershell
rustc --version
cargo --version
```

### 2. FFmpeg

ZoomBagel shells out to FFmpeg for H.264 + AAC encoding.

```powershell
winget install --id Gyan.FFmpeg -e
```

Verify:

```powershell
ffmpeg -version
```

### 3. Windows build tools

Some native crates need a C++ linker. Install **Visual Studio Build Tools** with the **Desktop development with C++** workload:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

### 4. Permissions

On first run, allow **camera** and **microphone** access for the terminal / ZoomBagel in Windows Privacy settings.

## Build and run

From PowerShell in this folder (sets up the MSVC linker env automatically):

```powershell
.\run.ps1
```

Or manually after opening a **x64 Native Tools** / Developer prompt:

```powershell
cargo run --release
```

Debug builds work too (`cargo run`) but release is much smoother for capture.

## Codec defaults

| Quality | Video              | Audio        |
|---------|--------------------|--------------|
| Low     | H.264 ~2.5 Mbps    | AAC 96 kbps  |
| Medium  | H.264 ~6 Mbps      | AAC 160 kbps |
| High    | H.264 ~12 Mbps     | AAC 192 kbps |

Container is always **MP4**. FFmpeg uses a hardware encoder when available (`h264_nvenc`, `h264_qsv`, `h264_amf`, or `h264_videotoolbox` on Mac), otherwise `libx264`.

## Project layout

```
src/
  main.rs              App entry
  app.rs               Control panel UI
  bubble.rs            Webcam bubble viewport
  settings.rs          Persisted prefs + quality presets
  capture/
    screen.rs          Screen / window capture (xcap)
    camera.rs          Webcam (nokhwa)
    audio.rs           Microphone (cpal)
  record/
    pipeline.rs        Recording orchestration
    compose.rs         Circular webcam + ring compositing
    ffmpeg.rs          FFmpeg encode process
```

## macOS notes

```bash
git clone https://github.com/macyo/ZoomBagel.git
cd ZoomBagel
xcode-select --install
brew install rustup ffmpeg
rustup-init   # then restart the terminal
cargo run --release
```

Grant camera, microphone, and screen-recording permissions when prompted.

## License

MIT
