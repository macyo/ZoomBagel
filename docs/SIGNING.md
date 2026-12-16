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

## Windows Authenticode

The current NSIS script produces unsigned test builds. No signing credentials
are stored in this project. For distribution choose one of these routes.

- For a direct installer, use [Azure Artifact Signing Public Trust](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)
  if eligible, or a publicly trusted Authenticode certificate from a CA.
  Keep one publisher identity across releases. A signature identifies the
  publisher, but new downloads can still prompt [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation).
  EV no longer provides immediate reputation.
- For Microsoft Store distribution, create and submit an MSIX package through
  Partner Center. Microsoft signs the certified MSIX. Uploading the current
  NSIS installer alone does not provide this benefit.

### Direct-download release checklist

1. Validate the public publisher identity, create the Public Trust profile,
   grant the signing identity access to that profile and configure the
   [SignTool integration](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations).
   For Azure, keep the regional endpoint, account name and certificate profile
   name in the local metadata JSON. Never commit signing keys or credentials.
2. Build and stage the final binaries. Verify the provenance and licensing of
   FFmpeg and its DLL. Preserve valid vendor signatures. Sign the application
   and cover any unsigned executable dependencies you distribute, including
   the generated uninstaller, before the installer is finalized.
   Configure the packager signing hook so that staging or rebuilding cannot
   replace signed files. The current scripts do not yet perform these steps.
3. Sign the final installer last. For Azure, use the following pattern on each
   file at the appropriate step with the x64 SDK and matching x64 Dlib.

```powershell
& $SignTool sign /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 /dlib $Dlib /dmdf $Metadata $File
if ($LASTEXITCODE) { throw "Signing failed for $File" }
& $SignTool verify /pa /all /v $File
if ($LASTEXITCODE) { throw "Verification failed for $File" }
$signature = Get-AuthenticodeSignature -LiteralPath $File
if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) {
    throw "Missing valid timestamped signature for $File"
}
$signature.SignerCertificate.Subject
```

4. Confirm the expected publisher. Compute release hashes after signing.
   Download and install the exact artifact on a clean Windows machine,
   verify the installed binaries, record a short clip, and test uninstall.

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
