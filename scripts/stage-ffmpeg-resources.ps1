# Stage Windows FFmpeg + notices into packaging/bundle for cargo-packager.
# NSIS places resources next to the exe, so we nest under resources/bin/.
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Src = Join-Path $Root "vendor\ffmpeg\windows-x86_64\ffmpeg.exe"
$Bundle = Join-Path $Root "packaging\bundle"

if (-not (Test-Path $Src)) {
    Write-Error "Missing bundled FFmpeg at $Src. Run .\scripts\build-ffmpeg-windows.ps1 first."
}

if (Test-Path $Bundle) { Remove-Item -Recurse -Force $Bundle }
$Bin = Join-Path $Bundle "resources\bin"
New-Item -ItemType Directory -Force -Path $Bin | Out-Null
Copy-Item -Force $Src (Join-Path $Bin "ffmpeg.exe")

# MinGW-built ffmpeg.exe needs winpthread at runtime (same folder).
$VendorDir = Split-Path $Src
$WinPthread = Join-Path $VendorDir "libwinpthread-1.dll"
if (-not (Test-Path $WinPthread)) {
    foreach ($candidate in @(
        "C:\msys64\mingw64\bin\libwinpthread-1.dll",
        "D:\a\_temp\msys64\mingw64\bin\libwinpthread-1.dll"
    )) {
        if (Test-Path $candidate) {
            Copy-Item -Force $candidate $WinPthread
            break
        }
    }
}
if (Test-Path $WinPthread) {
    Copy-Item -Force $WinPthread (Join-Path $Bin "libwinpthread-1.dll")
} else {
    Write-Warning "libwinpthread-1.dll not found; bundled ffmpeg.exe may fail to start on clean machines"
}

$Notices = Join-Path $Root "THIRD_PARTY_NOTICES.md"
if (Test-Path $Notices) {
    Copy-Item -Force $Notices (Join-Path $Bundle "THIRD_PARTY_NOTICES.md")
}
$Copying = Join-Path $Root "vendor\ffmpeg\COPYING.LGPLv2.1"
$CopyingSrc = Join-Path $Root "vendor\ffmpeg\src-ffmpeg\COPYING.LGPLv2.1"
if (Test-Path $Copying) {
    Copy-Item -Force $Copying (Join-Path $Bundle "COPYING.LGPLv2.1")
} elseif (Test-Path $CopyingSrc) {
    Copy-Item -Force $CopyingSrc (Join-Path $Bundle "COPYING.LGPLv2.1")
} else {
    Write-Warning "COPYING.LGPLv2.1 not found; package will lack FFmpeg licence text"
}

Write-Host "Staged $(Join-Path $Bin 'ffmpeg.exe')"
