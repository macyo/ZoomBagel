# Build ZoomBagel NSIS installer with cargo-packager (bundled LGPL FFmpeg).
# Output is not Authenticode-signed; SmartScreen may warn.
# Requires: Rust MSVC toolchain, cargo-packager 0.11.8, vendor FFmpeg from build-ffmpeg-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "cargo not found on PATH"
}

cargo packager --help 2>$null | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error "Install cargo-packager first: cargo install cargo-packager --version 0.11.8 --locked"
}

& "$PSScriptRoot\stage-ffmpeg-resources.ps1"

New-Item -ItemType Directory -Force -Path dist | Out-Null
cargo packager --release --formats nsis
if ($LASTEXITCODE -ne 0) { Write-Error "cargo packager failed" }

$Staged = Join-Path (Get-Location) "packaging\bundle\resources\bin\ffmpeg.exe"
if (-not (Test-Path $Staged)) {
    Write-Error "Staged FFmpeg missing after package: $Staged"
}

Write-Host "Artifacts under .\dist — not Authenticode-signed. See docs\SIGNING.md."
Write-Host "Bundled FFmpeg was staged at $Staged (NSIS embeds packaging/bundle under the install root)."
