# Build a pinned LGPL FFmpeg for ZoomBagel (Windows / Media Foundation).
# Wrapper: prefers MSYS2 bash + scripts/build-ffmpeg-windows.sh (same path as CI).
# Does NOT enable GPL, nonfree, or version-3-only components. No libx264.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Sh = Join-Path $PSScriptRoot "build-ffmpeg-windows.sh"
if (-not (Test-Path $Sh)) {
    Write-Error "Missing $Sh"
}

# Prefer the MSYS2 bash that setup-msys2 / a local install provides.
$BashCandidates = @(
    $env:MSYS2_BASH,
    "C:\msys64\usr\bin\bash.exe",
    "D:\a\_temp\msys64\usr\bin\bash.exe"
) | Where-Object { $_ }

$BashExe = $null
foreach ($candidate in $BashCandidates) {
    if ($candidate -and (Test-Path $candidate)) {
        $BashExe = $candidate
        break
    }
}
if (-not $BashExe) {
    $cmd = Get-Command bash -ErrorAction SilentlyContinue
    if ($cmd) { $BashExe = $cmd.Source }
}
if (-not $BashExe) {
    Write-Error "MSYS2 bash not found. Install MSYS2 MinGW64 (make, nasm, gcc) or run under shell: msys2."
}

Write-Host "Using bash: $BashExe"
$env:MSYSTEM = "MINGW64"
$env:CHERE_INVOKING = "1"

# Convert Windows path for bash; MSYS2 bash accepts mixed paths.
$ShUnix = ($Sh -replace '\\', '/')
& $BashExe -lc "/usr/bin/bash '$ShUnix'"
if ($LASTEXITCODE -ne 0) { Write-Error "FFmpeg build failed" }
