# Contributing to ZoomBagel

Thanks for helping improve ZoomBagel.

## Development

1. Install [Rust](https://rustup.rs). For `cargo run` without a packaged app, also put **FFmpeg** on your `PATH` (developer fallback). Release packages bundle a pinned LGPL build instead.
2. Clone [macyo/ZoomBagel](https://github.com/macyo/ZoomBagel).
3. Build:

```bash
cargo build --release
cargo run --release
```

On Windows you can use `.\run.ps1`. To package locally, build vendored FFmpeg first (`scripts/build-ffmpeg-macos.sh` / `scripts/build-ffmpeg-windows.ps1`).

## Platform branches

This repository currently maintains platform-focused branches (`macos`, `windows`). Prefer small, focused PRs. Call out any `#\[cfg(...)]` changes that need to land on both platforms.

## Code style

- Prefer clear, minimal changes that match existing module layout under `src/`.
- Do not commit binaries, signing keys, certificates, or personal recordings.
- Do not commit opaque FFmpeg binaries; use the pinned LGPL build scripts and provenance under `vendor/ffmpeg/` (see `docs/FFMPEG-DISTRIBUTION.md`).

## Pull requests

- Describe **what** changed and **why**.
- Note how you tested (OS, capture mode, short recording).
- Update `CHANGELOG.md` under `[Unreleased]` when user-visible behavior changes.

## Releases

Maintainers follow `docs/RELEASING.md`. Do not publish release tags unless you intend to cut a version.
