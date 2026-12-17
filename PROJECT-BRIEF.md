# ZoomBagel — Project Brief

## What it is

ZoomBagel is a cross-platform, local-first Rust screen recorder that saves MP4 recordings locally. The public product promise is that the core recorder remains free to download and use, without ads, a required account, or a forced cloud plan.

## Objectives

- Keep Windows and macOS recording behavior consistent and test each native package.
- Ship Windows updates through Microsoft Store and verify Developer ID signing and notarization for Mac downloads.

## Audience and owner

- **Owner:** Marcus H Eikeland.
- **Public audience:** people who need a simple, local-first screen recorder.

## Current status

- Canonical remote: `https://github.com/macyo/ZoomBagel.git`.
- [Windows Store listing](https://apps.microsoft.com/detail/9PHNHJ6Q0S36)
- [Open platform differences](https://github.com/macyo/ZoomBagel/issues?q=is%3Aissue+is%3Aopen+label%3Aparity)

## Next actions

1. Check the platform queue before planning a release.
2. Test the installed package on its target OS and record the result.
3. Verify distribution and update the release record.

## Constraints and risks

- No certificates, private keys, tokens, or credentials may enter the repository.
- Bundled FFmpeg uses an LGPL engineering approach (see `docs/FFMPEG-DISTRIBUTION.md`); legal review assumptions remain open.
- Unsigned builds trigger Windows/macOS security warnings and are unsuitable for broad public promotion.

## Sources of truth

- Application source: this repository.
- Public site: `/Users/marcus/projects/zoombagel-site`.
- Release policy: `docs/RELEASING.md` and `docs/SIGNING.md`.
