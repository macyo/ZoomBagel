# Build a pinned LGPL FFmpeg for ZoomBagel (Windows / Media Foundation).
# Does NOT enable GPL, nonfree, or version-3-only components. No libx264.
# Requires: MSYS2 (mingw64) with make, yasm/nasm, git, and a working toolchain.
# Run from an MSYS2 MinGW64 shell, or ensure those tools are on PATH.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$FfmpegTag = if ($env:FFMPEG_TAG) { $env:FFMPEG_TAG } else { "n7.1.1" }
$FfmpegRepo = if ($env:FFMPEG_REPO) { $env:FFMPEG_REPO } else { "https://github.com/FFmpeg/FFmpeg.git" }
$VendorDir = "windows-x86_64"
$OutDir = Join-Path $Root "vendor\ffmpeg\$VendorDir"
$SrcDir = Join-Path $Root "vendor\ffmpeg\src-ffmpeg"
$BuildDir = Join-Path $Root "vendor\ffmpeg\build-windows-x86_64"
$Prefix = Join-Path $BuildDir "prefix"

New-Item -ItemType Directory -Force -Path $OutDir, (Join-Path $Root "vendor\ffmpeg") | Out-Null

function Require-Cmd([string]$Name) {
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        Write-Error "Required command '$Name' not found. Install MSYS2 MinGW64 tools (git, make, nasm/yasm, gcc)."
    }
}

Require-Cmd git
# Prefer bash+make from MSYS2 for configure/make.
$Bash = Get-Command bash -ErrorAction SilentlyContinue
if (-not $Bash) {
    Write-Error "bash not found. Open an MSYS2 MinGW64 shell and re-run, or install Git Bash / MSYS2."
}

if (-not (Test-Path (Join-Path $SrcDir ".git"))) {
    Write-Host "Cloning FFmpeg $FfmpegTag…"
    if (Test-Path $SrcDir) { Remove-Item -Recurse -Force $SrcDir }
    git clone --depth 1 --branch $FfmpegTag $FfmpegRepo $SrcDir
} else {
    Write-Host "Updating FFmpeg checkout to $FfmpegTag…"
    git -C $SrcDir fetch --depth 1 origin "refs/tags/${FfmpegTag}:refs/tags/${FfmpegTag}" 2>$null
    git -C $SrcDir checkout -f $FfmpegTag
}

$Commit = (git -C $SrcDir rev-parse HEAD).Trim()
Write-Host "FFmpeg commit: $Commit"

if (Test-Path $BuildDir) { Remove-Item -Recurse -Force $BuildDir }
New-Item -ItemType Directory -Force -Path $BuildDir, $Prefix | Out-Null

# Configure/build inside bash so FFmpeg's configure script works.
$SrcUnix = ($SrcDir -replace '\\', '/')
$PrefixUnix = ($Prefix -replace '\\', '/')
$BuildUnix = ($BuildDir -replace '\\', '/')
# Convert Windows drive paths for MSYS if needed (C:\ -> /c/)
function To-MsysPath([string]$P) {
    if ($P -match '^([A-Za-z]):/(.*)$') {
        return "/$($Matches[1].ToLower())/$($Matches[2])"
    }
    if ($P -match '^([A-Za-z]):\\(.*)$') {
        $rest = $Matches[2] -replace '\\', '/'
        return "/$($Matches[1].ToLower())/$rest"
    }
    return ($P -replace '\\', '/')
}

$SrcMsys = To-MsysPath $SrcDir
$PrefixMsys = To-MsysPath $Prefix
$BuildMsys = To-MsysPath $BuildDir

# Out-of-tree + MinGW `make` breaks on MSYS `/d/...` SRC_PATH includes.
# Build in-tree and force MSYS make (`/usr/bin/make`) under MINGW64.
$ConfigureScript = @"
set -euo pipefail
export MSYSTEM=MINGW64
export PATH="/mingw64/bin:/usr/bin:`$PATH"
cd '$SrcMsys'
# Prefer MSYS make when present; MinGW make is fine for in-tree builds.
MAKE_BIN="make"
if [ -x /usr/bin/make ]; then MAKE_BIN=/usr/bin/make; fi
if [ -f ffbuild/config.mak ] || [ -f config.mak ]; then
  "`$MAKE_BIN" distclean || true
fi
# Prefer the MSYS2 MinGW toolchain (avoid a stray C:\mingw64 on GHA PATH).
export PATH="/c/msys64/mingw64/bin:/mingw64/bin:/usr/bin:`$PATH"
# Avoid --disable-everything: with n7.1.1 + h264 it can omit aom_film_grain.o
# and fail linking (undefined ff_aom_uninit_film_grain_params) on MinGW CI.
./configure \
  --prefix='$PrefixMsys' \
  --disable-autodetect \
  --disable-gpl \
  --disable-nonfree \
  --disable-version3 \
  --disable-doc \
  --disable-htmlpages \
  --disable-manpages \
  --disable-podpages \
  --disable-txtpages \
  --disable-ffplay \
  --disable-ffprobe \
  --disable-network \
  --disable-debug \
  --enable-ffmpeg \
  --enable-avcodec \
  --enable-avformat \
  --enable-avutil \
  --enable-swscale \
  --enable-swresample \
  --enable-mediafoundation \
  --enable-encoder=h264_mf,aac,rawvideo \
  --enable-decoder=rawvideo,aac,h264,pcm_s16le \
  --enable-muxer=mp4,ipod,null \
  --enable-demuxer=rawvideo,aac,mov,wav \
  --enable-protocol=file,pipe \
  --enable-filter=scale,setpts,aresample,anull,null,format \
  --enable-parser=h264,aac \
  --enable-bsf=aac_adtstoasc,extract_extradata
# Keep make serial on Windows/GHA: parallel `ar` truncates object paths
# (e.g. libavfilter/vf_sc) when a stray C:\mingw64 ar ends up on PATH.
export PATH="/c/msys64/mingw64/bin:/mingw64/bin:/usr/bin"
"`$MAKE_BIN" -j1
"`$MAKE_BIN" install
"@

$TmpSh = Join-Path $BuildDir "build.sh"
[IO.File]::WriteAllText($TmpSh, ($ConfigureScript -replace "`r`n","`n"), [Text.UTF8Encoding]::new($false))

# Prefer MSYS2 bash directly (avoid msys2_shell.cmd first-time setup on CI).
$BashExe = $null
foreach ($candidate in @("C:\msys64\usr\bin\bash.exe", "bash")) {
    if ($candidate -eq "bash") {
        $cmd = Get-Command bash -ErrorAction SilentlyContinue
        if ($cmd) { $BashExe = $cmd.Source; break }
    } elseif (Test-Path $candidate) {
        $BashExe = $candidate
        break
    }
}
if (-not $BashExe) { Write-Error "bash not found for FFmpeg build" }

# Do not use `bash --login` / msys2_shell.cmd here: on GHA that re-runs MSYS
# first-time setup and then `gcc` cannot link. Plain bash + PATH is enough.
$env:MSYSTEM = "MINGW64"
$env:CHERE_INVOKING = "1"
& $BashExe $TmpSh
if ($LASTEXITCODE -ne 0) { Write-Error "FFmpeg build failed" }

$Built = Join-Path $Prefix "bin\ffmpeg.exe"
if (-not (Test-Path $Built)) {
    # Some installs use .exe under bin
    $Built = Join-Path $Prefix "bin\ffmpeg"
}
Copy-Item -Force $Built (Join-Path $OutDir "ffmpeg.exe")

$Copying = Join-Path $SrcDir "COPYING.LGPLv2.1"
if (Test-Path $Copying) {
    Copy-Item -Force $Copying (Join-Path $Root "vendor\ffmpeg\COPYING.LGPLv2.1")
}

$OutExe = Join-Path $OutDir "ffmpeg.exe"
$Sha = (Get-FileHash -Algorithm SHA256 $OutExe).Hash.ToLower()
$VersionLine = & $OutExe -version 2>$null | Select-Object -First 1
$BuiltAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")

@"
ffmpeg_tag=$FfmpegTag
ffmpeg_commit=$Commit
ffmpeg_repo=$FfmpegRepo
platform=windows
arch=x86_64
vendor_dir=$VendorDir
sha256=$Sha
built_at=$BuiltAt
configure=--disable-gpl --disable-nonfree --disable-version3 --enable-mediafoundation --enable-encoder=h264_mf,aac,rawvideo (see scripts/build-ffmpeg-windows.ps1)
version_line=$VersionLine
"@ | Set-Content -Path (Join-Path $OutDir "BUILD_INFO.txt") -Encoding UTF8

Write-Host "Wrote $OutExe"
Write-Host "SHA-256: $Sha"
& $OutExe -hide_banner -encoders 2>$null | Select-String -Pattern "h264_mf|aac"
Write-Host "Windows LGPL FFmpeg build OK."
