# Security and privacy

ZoomBagel is a **local-first** screen recorder. Recording, compositing, and encoding happen on your computer. The app does not require a ZoomBagel account and does not upload your recordings to a ZoomBagel cloud service.

## What ZoomBagel accesses

Depending on OS prompts and your settings, ZoomBagel may use:

| Permission | Why |
|------------|-----|
| **Screen recording** | Capture the display or a window |
| **Camera** | Circular webcam bubble / overlay in the video |
| **Microphone** | Audio track in the exported MP4 |
| **Filesystem** | Save MP4s to a folder you choose |

Grant only what you need in System Settings (macOS) or Privacy settings (Windows).

## Source availability

Source code is at [github.com/macyo/ZoomBagel](https://github.com/macyo/ZoomBagel). Prefer building from a tagged commit when auditing behavior.

## Downloads, signatures, and checksums

When binary releases are published:

- Prefer verifying **SHA-256** checksums (`SHA256SUMS.txt`) against the files you downloaded ([RELEASING.md](RELEASING.md)).
- **Signed / notarized** installers will be documented per release when those steps are actually performed ([SIGNING.md](SIGNING.md)).

Until a given release’s notes explicitly say otherwise, assume installers are
**not Developer ID signed or notarized**; macOS may display a security warning.
Any ad-hoc signature is not a public trust signature. This document does **not**
claim that current downloads are Developer ID–signed, notarized, malware-scanned,
or publicly mirrored.

## FFmpeg

Release packages include a **bundled LGPL FFmpeg** binary built from a pinned upstream tag (see [FFMPEG-DISTRIBUTION.md](FFMPEG-DISTRIBUTION.md)). ZoomBagel runs that binary as a subprocess for encode/mux. Developer builds may fall back to `ffmpeg` on `PATH` when Resources are absent.

## Reporting vulnerabilities

See [SECURITY.md](../SECURITY.md). Please report security issues privately rather than in public issues.
