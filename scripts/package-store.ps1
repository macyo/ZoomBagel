# Build an unsigned x64 submission for Microsoft Store certification.
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $Root
$Sdk = [Environment]::GetFolderPath('ProgramFilesX86')
$Tool = Get-ChildItem "$Sdk\Windows Kits\10\bin\*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$Tool) { throw 'Install Windows SDK with MakeAppx.' }
$Manifest = Join-Path $Root 'packaging\windows\AppxManifest.xml'
$PackageInfo = ([xml](Get-Content -LiteralPath $Manifest -Raw)).Package
$Version = $PackageInfo.Identity.Version
$AppExe = $PackageInfo.Applications.Application.Executable
if ($AppExe -cne 'ZipBagel.exe') { throw 'Expected ZipBagel.exe as the Store launch target.' }
if ($Version -notmatch '^\d+\.\d+\.\d+\.0$') { throw 'Reserve the last version field for the Store.' }
$HostInfo = rustc -vV
if ($HostInfo -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Use x64 Windows MSVC Rust.' }
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Rust release build failed' }
$Meta = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot locate Cargo target' }
$Exe = Join-Path $Meta.target_directory 'release\zoombagel.exe'
$Vendor = Join-Path $Root 'vendor\ffmpeg\windows-x86_64'
$Dist = New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist')
$Stage = Join-Path $Dist.FullName ("store-work-" + [guid]::NewGuid())
$Bin = New-Item -ItemType Directory -Path "$Stage\resources\bin" -Force
$Assets = New-Item -ItemType Directory -Path "$Stage\Assets"
Copy-Item -LiteralPath $Manifest -Destination "$Stage\AppxManifest.xml"
Copy-Item -LiteralPath $Exe -Destination (Join-Path $Stage $AppExe)
Copy-Item -LiteralPath "$Vendor\ffmpeg.exe" -Destination $Bin.FullName
if (Test-Path -LiteralPath "$Vendor\libwinpthread-1.dll") {
    Copy-Item -LiteralPath "$Vendor\libwinpthread-1.dll" -Destination $Bin.FullName
}
Copy-Item -LiteralPath 'THIRD_PARTY_NOTICES.md','vendor\ffmpeg\COPYING.LGPLv2.1' -Destination $Stage

# Check the encoder without a developer's MinGW on PATH.
$OldPath = $env:Path
try {
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $Encoders = & "$Stage\resources\bin\ffmpeg.exe" -hide_banner -encoders | Out-String
    if ($LASTEXITCODE -or $Encoders -notmatch '\bh264_mf\b' -or $Encoders -notmatch '\baac\b') {
        throw 'Staged FFmpeg failed H.264/AAC check. Verify runtime DLLs.'
    }
} finally { $env:Path = $OldPath }

Add-Type -AssemblyName System.Drawing
$Icon = [Drawing.Image]::FromFile("$Root\assets\icon.png")
try {
    foreach ($Logo in @{ StoreLogo=50; Small=44; Medium=150 }.GetEnumerator()) {
        foreach ($Scale in 100,200) {
            $Size = [int]($Logo.Value * $Scale / 100)
            $Name = $Logo.Key
            if ($Scale -ne 100) { $Name += ".scale-$Scale" }
            $Image = [Drawing.Bitmap]::new($Size, $Size)
            $Graphics = [Drawing.Graphics]::FromImage($Image)
            try {
                $Graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $Graphics.DrawImage($Icon, 0, 0, $Size, $Size)
                $Image.Save((Join-Path $Assets.FullName "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
            } finally { $Graphics.Dispose(); $Image.Dispose() }
        }
    }
} finally { $Icon.Dispose() }

$Package = Join-Path $Dist.FullName ("ZipBagel_" + $Version + "_x64.msix")
& $Tool.FullName pack /d $Stage /p $Package /o
if ($LASTEXITCODE) { throw 'MakeAppx packaging failed' }
Get-FileHash -LiteralPath $Package -Algorithm SHA256
