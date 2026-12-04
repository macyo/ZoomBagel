# Releasing ZoomBagel

Exact maintainer checklist for a trustworthy public download. Follow in order.

Versioning uses **SemVer** in `Cargo.toml` and Git tags such as **`v0.1.0`**.

## Preconditions

- [ ] `Cargo.toml` `version` matches the intended tag (e.g. `0.1.0` → `v0.1.0`)
- [ ] `CHANGELOG.md` updated; move `[Unreleased]` notes into the version section
- [ ] CI green on the commit you will tag ([`.github/workflows/ci.yml`](../.github/workflows/ci.yml))
- [ ] Bundled LGPL FFmpeg is built from the pinned scripts (`n7.1.1`) or will be built in the Release workflow — end users must **not** be told to install FFmpeg
- [ ] Signing credentials available only if you intend to sign this build ([SIGNING.md](SIGNING.md))

## 1. Build

### Local (optional smoke)

```bash
# macOS
./scripts/build-ffmpeg-macos.sh
./scripts/package-macos.sh   # fails if vendor ffmpeg missing; asserts Contents/Resources/bin/ffmpeg

# Windows (PowerShell + MSYS2 MinGW64 tools)
.\scripts\build-ffmpeg-windows.ps1
.\scripts\package-windows.ps1
```

### Automated draft assets

```bash
git tag -a v0.1.0 -m "ZoomBagel v0.1.0"
git push origin v0.1.0
```

Or run **Release** via `workflow_dispatch` and pass an **existing** tag such as
`tag=v0.1.0` (must already exist and match `v*`; the workflow builds that exact
commit, not the branch tip).

The workflow creates a **draft** GitHub Release with platform packages + `SHA256SUMS.txt`.
It does **not** publish and does **not** Developer ID–sign or notarize.

## 2. Test on a clean machine

- [ ] Install on a Mac that never built the project; confirm Gatekeeper / security warnings (**not Developer ID signed or notarized**) and that recording works after granting permissions
- [ ] Install on a clean Windows PC; confirm SmartScreen behavior for an Authenticode-unsigned installer and a short recording
- [ ] Confirm ZoomBagel reports ready **without** a separate FFmpeg install and encodes MP4 (VideoToolbox / Media Foundation)

## 3. Sign (when credentials exist)

- [ ] Windows: Authenticode + timestamp on the NSIS installer ([SIGNING.md](SIGNING.md))
- [ ] macOS: Developer ID sign app/DMG, hardened runtime, entitlements as needed

## 4. Notarize Mac (when credentials exist)

- [ ] `notarytool submit` … `--wait`
- [ ] `stapler staple` the DMG (and app if distributed separately)

## 5. Verify signatures

### macOS

```bash
codesign --verify --deep --strict --verbose=2 ZoomBagel.app
spctl --assess --type open --context context:primary-signature -v ZoomBagel_*.dmg
xcrun stapler validate ZoomBagel_*.dmg
```

### Windows

```powershell
signtool verify /pa /v .\ZoomBagel_*_x64-setup.exe
Get-AuthenticodeSignature .\ZoomBagel_*_x64-setup.exe
```

## 6. Generate checksums

If you rebuilt or re-signed locally, regenerate sums for the **exact** files you will attach:

```bash
# macOS / Linux
shasum -a 256 ZoomBagel_*.dmg ZoomBagel_*.zip > SHA256SUMS.txt

# Windows PowerShell
Get-FileHash -Algorithm SHA256 .\ZoomBagel_*_x64-setup.exe |
  ForEach-Object { "{0}  {1}" -f $_.Hash.ToLower(), $_.Path.Split('\')[-1] } |
  Set-Content -Encoding ascii SHA256SUMS.txt
```

## 7. Create / update draft GitHub Release

- [ ] Open the draft from the Release workflow (or create one manually)
- [ ] Attach: macOS DMG (and/or signed app zip), Windows NSIS `.exe`, `SHA256SUMS.txt`
- [ ] Release notes: features, bundled LGPL FFmpeg (no separate install), and signing status **truthfully** (e.g. “not Developer ID signed or notarized; macOS may display a security warning”)

## 8. Verify downloaded assets

Download each asset from the draft URL (not your local copy):

```bash
# macOS / Linux
shasum -a 256 -c SHA256SUMS.txt
```

```powershell
# Windows — compare to SHA256SUMS.txt lines
Get-FileHash -Algorithm SHA256 .\ZoomBagel_*_x64-setup.exe
```

## 9. Publish

- [ ] Mark the GitHub Release as published (non-draft) only when ready
- [ ] Confirm the repository visibility matches your intent (public downloads require a public repo or appropriate release permissions)

## 10. Update website links

- [ ] Point download buttons at the published release asset URLs
- [ ] Link to `SHA256SUMS.txt` and this repo’s source tag
- [ ] Do not claim malware scanning, notarization, or signing unless true for those files

## FFmpeg redistribution note

Release packages **do** ship a pinned LGPL FFmpeg build (see [FFMPEG-DISTRIBUTION.md](FFMPEG-DISTRIBUTION.md), [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md), `vendor/ffmpeg/PROVENANCE.md`).

Before calling a release “compliance-cleared”:

1. Confirm `BUILD_INFO.txt` / provenance for the exact bytes you ship
2. Confirm notices + `COPYING.LGPLv2.1` are inside the package resources
3. Complete any remaining legal review (static vs shared, trademarks, jurisdiction) — the docs describe an engineering approach, not counsel sign-off

## Rollback

- Keep the previous release published
- Delete or mark the bad tag/release only after communicating with users
- Never reuse a tag for different bytes
