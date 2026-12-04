# ZoomBagel — Project Brief

## What it is

ZoomBagel is a cross-platform, local-first Rust screen recorder that saves MP4 recordings locally. The public product promise is that the core recorder remains free to download and use, without ads, a required account, or a forced cloud plan.

## Objectives

- Produce safe, testable private-beta packages for Windows and macOS (not Developer ID signed or notarized).
- Establish a reproducible release process before public distribution.
- Later, add signing, macOS notarization, checksums, and public GitHub Releases.

## Audience and owner

- **Owner:** Marcus H Eikeland.
- **Initial audience:** invited private-beta testers.
- **Public audience:** people who need a simple, local-first screen recorder.

## Current status

- Canonical remote: `https://github.com/macyo/ZoomBagel.git`.
- Packaging scripts and release documentation are present but uncommitted; they require local build validation and independent QA.
- **No public release is authorised.** Current packages must be labelled private beta and **not Developer ID signed or notarized** until code signing and notarization are in place.

## Next actions

1. Validate the existing native packaging scripts without overwriting unrelated local work.
2. Run the resulting package on clean test machines where available.
3. Complete independent QA and address findings.
4. Only then choose signing/notarization and public-release timing.

## Constraints and risks

- No certificates, private keys, tokens, or credentials may enter the repository.
- Bundled FFmpeg uses an LGPL engineering approach (see `docs/FFMPEG-DISTRIBUTION.md`); legal review assumptions remain open.
- Unsigned builds trigger Windows/macOS security warnings and are unsuitable for broad public promotion.

## Sources of truth

- Application source: this repository.
- Public site: `/Users/marcus/projects/zoombagel-site`.
- Release policy: `docs/RELEASING.md` and `docs/SIGNING.md`.
