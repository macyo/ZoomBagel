# Code signing and notarization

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

## macOS signing and notarization

Set up the Finder layout tool once from the repository root. Both local
and notarized images use this layout and the Swift background renderer.

```bash
python3 -m venv target/dmg-tools
target/dmg-tools/bin/python -m pip install -r packaging/dmg-requirements.txt
```

The default `./scripts/package-macos.sh` produces an ad-hoc build for local
testing. CI uses this mode. For distribution, use the following steps on a
Mac with the Developer ID Application certificate and its private key in
Keychain. Keep the same signing team and bundle identifier across updates.

First, find the signing identity and save a notarization profile. Enter the
app-specific password at the secure prompt. Skip the second command if the
profile already exists.

```bash
security find-identity -v -p codesigning
xcrun notarytool store-credentials ZoomBagel --apple-id "<Apple Account email>" --team-id "<team ID>"
```

After staging the vendor FFmpeg build as described in [RELEASING.md](RELEASING.md),
run the following with the certificate fingerprint from the first command.

```bash
MACOS_CODESIGN_IDENTITY="<Developer ID Application SHA-1 fingerprint>" \
NOTARY_PROFILE="ZoomBagel" ./scripts/package-macos.sh --notarize
```

The script signs FFmpeg first and then the app with hardened runtime and
camera and microphone entitlements. It signs the disk image, submits it
to Apple, staples and validates the ticket, and checks Gatekeeper for the
disk image and app. Share the resulting `dist/ZoomBagel_*_notarized.dmg`
after the script succeeds. Only the DMG receives a stapled ticket. Its
SHA-256 checksum is written beside it.

On a fresh Mac, verify that Record asks for screen access before the
countdown. Choose Quit & Reopen after granting permission, record, quit,
and confirm that a second recording works without changing settings.
