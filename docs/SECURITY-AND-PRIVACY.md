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

Encoding uses an **external FFmpeg** binary on your `PATH`. ZoomBagel does not currently ship FFmpeg. Your FFmpeg build is a separate trust boundary (install it from a source you trust).

## Reporting vulnerabilities

See [SECURITY.md](../SECURITY.md). Please report security issues privately rather than in public issues.
