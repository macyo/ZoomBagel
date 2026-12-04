# Build ZoomBagel NSIS installer with cargo-packager.
# Output is not Authenticode-signed; SmartScreen may warn.
# Requires: Rust MSVC toolchain, cargo-packager 0.11.8
$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "cargo not found on PATH"
}

cargo packager --help 2>$null | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error "Install cargo-packager first: cargo install cargo-packager --version 0.11.8 --locked"
}

New-Item -ItemType Directory -Force -Path dist | Out-Null
cargo packager --release --formats nsis
Write-Host "Artifacts under .\dist — not Authenticode-signed. See docs\SIGNING.md."
