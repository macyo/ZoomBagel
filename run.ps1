# Launch ZoomBerry with the MSVC build environment available (needed for cargo on Windows).
$ErrorActionPreference = "Stop"

$vcvars = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
if (-not (Test-Path $vcvars)) {
    $vcvars = "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
}

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root
$env:CARGO_TARGET_DIR = Join-Path $root "target"

if (Test-Path $vcvars) {
    cmd /c "`"$vcvars`" && set `"CARGO_TARGET_DIR=$env:CARGO_TARGET_DIR`" && cargo run --release"
} else {
    Write-Host "MSVC Build Tools not found; trying cargo directly..."
    cargo run --release
}
