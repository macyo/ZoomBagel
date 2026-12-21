# Changelog

All notable changes to ZoomBagel are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.9] - 2026-12-21

- On macOS, Stop shows “Saving…” immediately. Encoding microphone audio during recording shortens the wait for long MP4s. If live encoding fails, ZipBagel retries with the saved WAV.

## [0.1.8] - 2026-12-20

- Launch as ZipBagel on Apple Silicon with the same purple ring and recording workflow.
- Start with fresh settings and save new recordings to Movies/ZipBagel with a zipbagel- prefix. Existing files stay in place.

## [0.1.7] - 2026-12-18

### macOS fixes

- Drag ZoomBagel to Applications using the installer arrow, or double-click to install before recording permissions are requested.
- Check microphone access and wait for fresh input before the countdown, even in a quiet room.
- Show green microphone bars on a dark background so they stay visible over bright windows.

## [0.1.6] - 2026-12-17

### Stability fixes

- Check macOS screen recording access before the five-second countdown and prompt once per session.
- Use the ZoomBagel icon in Finder and while the app is running.
- Add a Developer ID signing and notarization option for macOS disk images.
- Isolate takes, retain recovery files after export failures and prevent duplicate instances.
- Pace video against recorded microphone samples. Report input failures and save partial takes when possible.
- Retry unavailable cameras and meters. Disable capture settings during recordings.
- Exclude the webcam when disabled and reset stale window selections.

## [0.1.5] - 2026-12-14

### Fixed

- Windows release CI: build LGPL FFmpeg under the `msys2` shell so MinGW `make`/`gcc`/`ar` are used instead of Strawberry Perl / missing `make` on the default pwsh PATH.

## [0.1.4] - 2026-12-14

### Fixed

- Windows release CI PATH handling so MSYS2 MinGW tools are found while still ignoring stray `C:\mingw64`.

## [0.1.3] - 2026-12-14

### Fixed

- Windows CI: serial MinGW `make -j1` and MSYS2-only PATH so `ar` no longer truncates FFmpeg object names.

## [0.1.2] - 2026-12-14

### Fixed

- Windows CI LGPL FFmpeg link failure (`ff_aom_uninit_film_grain_params`) by dropping `--disable-everything` in the MinGW configure.

## [0.1.1] - 2026-12-14

### Fixed

- Webcam bubble position/size in recordings on HiDPI displays (Retina Macs and scaled Windows desktops).
- macOS DMG packaging: ad-hoc-sign the `.app` **before** creating the disk image so Gatekeeper/TCC see a stable `com.macyo.zoombagel` identity (fixes private-test failures from the first v0.1.0 DMG).

## [0.1.0] - 2026-12-04

First public tagged release with bundled LGPL FFmpeg.

### Added

- Local-first screen + webcam bubble recorder (macOS / Windows).
- Full-screen or window capture, mic audio, H.264 MP4 export.
- Circular webcam HUD with countdown-in-bubble and basic settings persistence.
- Release packaging scaffolding (`cargo-packager`), CI/release workflows, and trust documentation.
- Bundled LGPL FFmpeg (`n7.1.1`) in packages; VideoToolbox / Media Foundation only (no libx264).

[Unreleased]: https://github.com/macyo/ZoomBagel/compare/v0.1.5...HEAD
[0.1.5]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.5
[0.1.4]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.4
[0.1.3]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.3
[0.1.2]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.2
[0.1.1]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.1
[0.1.0]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.0
