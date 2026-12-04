# Changelog

All notable changes to ZoomBagel are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Release packaging scaffolding (`cargo-packager`), CI/release workflows, and trust documentation.
- Bundled LGPL FFmpeg (`n7.1.1`) in packages; VideoToolbox / Media Foundation only (no libx264).

## [0.1.0] - TBD

First tagged release candidate once packaging artifacts are verified.

### Added

- Local-first screen + webcam bubble recorder (macOS / Windows).
- Full-screen or window capture, mic audio, H.264 MP4 export via bundled/LGPL-compatible FFmpeg.
- Circular webcam HUD with countdown-in-bubble and basic settings persistence.

[Unreleased]: https://github.com/macyo/ZoomBagel/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/macyo/ZoomBagel/releases/tag/v0.1.0
