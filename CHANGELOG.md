# Changelog

All notable changes to ZipBagel are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## Windows 0.1.9 (Store 1.0.9.0)

Recording fix db218ac, issue #10.

- Show saving feedback immediately after Stop and encode microphone audio during recording to shorten long MP4 exports. Keep WAV recovery and retry from it if live audio encoding fails.

## Windows 0.1.8 (Store 1.0.8.0)

- Rename ZoomBagel to ZipBagel on the existing Microsoft Store product and launch it as ZipBagel.exe.
- Start with fresh settings and save new recordings under Videos/ZipBagel by default.
  Previous recordings and preferences remain untouched. Select a custom folder again if needed.

### 0.1.6 stability fixes

- Windows checks the selected capture source and microphone before starting the countdown.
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
