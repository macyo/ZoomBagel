# Code signing and notarization (placeholders)

ZoomBagel’s CI **does not** currently perform Windows Authenticode signing or
macOS Developer ID signing / notarization. Until those credentials are
configured and verified, treat release binaries as **not Developer ID signed
or notarized**; macOS may display a security warning.

Any ad-hoc signature that tooling may apply locally is **not** a public trust
signature (it does not replace Developer ID + notarization).

Do not claim that downloads are Developer ID–signed, notarized, or
Gatekeeper-approved unless the steps below have been completed for that exact
artifact.

## Windows — Authenticode + timestamping

**Requirements (paid / org):** a code-signing certificate (OV/EV) and a
timestamp URL from your CA.

**Typical post-packaging step** (after `scripts/package-windows.ps1`):

```powershell
# PLACEHOLDER — replace certificate selection and paths
signtool sign `
  /fd SHA256 `
  /tr http://timestamp.digicert.com `
  /td SHA256 `
  /a `
  .\dist\ZoomBagel_*_x64-setup.exe
```

Verify:

```powershell
signtool verify /pa /v .\dist\ZoomBagel_*_x64-setup.exe
Get-AuthenticodeSignature .\dist\ZoomBagel_*_x64-setup.exe
```

**CI secrets (not wired yet):** e.g. `WINDOWS_CERT_PFX_BASE64`,
`WINDOWS_CERT_PASSWORD`. Never commit `.pfx` / `.p12` files.

## macOS — Developer ID, hardened runtime, notarization, stapling

**Requirements (paid Apple Developer Program):** Developer ID Application
certificate, App Store Connect API key or Apple ID with app-specific password,
and `notarytool` / `stapler` (Xcode).

**Unsigned packager output** from `scripts/package-macos.sh` produces `.app` /
`.dmg` under `dist/`. Signing is a **separate** maintainer step:

```bash
# PLACEHOLDER — replace identity name and paths
APP="dist/ZoomBagel.app"
DMG="dist/ZoomBagel_0.1.0_aarch64.dmg"   # actual filename may vary

codesign --force --deep --options runtime \
  --sign "Developer ID Application: EXAMPLE (TEAMID)" \
  "$APP"

# Prefer signing the .app then building/signing the .dmg, or sign the DMG
# according to your packaging flow.
xcrun notarytool submit "$DMG" \
  --key AuthKey_EXAMPLE.p8 \
  --key-id EXAMPLE \
  --issuer EXAMPLE-UUID \
  --wait

xcrun stapler staple "$DMG"
```

Verify:

```bash
codesign --verify --deep --strict --verbose=2 "$APP"
spctl --assess --type open --context context:primary-signature -v "$DMG"
xcrun stapler validate "$DMG"
```

**CI secrets (not wired yet):** e.g. `APPLE_API_KEY_P8`, `APPLE_API_KEY_ID`,
`APPLE_API_ISSUER`, `APPLE_TEAM_ID`, `MACOS_CODESIGN_IDENTITY`. Never commit
`AuthKey_*.p8` or keychains to the repository.

## Hardened runtime entitlements

If capture/camera entitlements are required for the signed app, add an
explicit entitlements plist and pass `--entitlements` to `codesign`. Document
any entitlement changes in the release checklist (`docs/RELEASING.md`).

## Related

- Release checklist: [RELEASING.md](RELEASING.md)
- Trust / privacy overview: [SECURITY-AND-PRIVACY.md](SECURITY-AND-PRIVACY.md)
