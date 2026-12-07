# OmniMouse Studio - Windows Portable & Setup Installer Builder
# Compiles release binary, packages portable .exe, compiles Inno Setup installer, and writes SHA256SUMS.txt

param(
    [string]$VersionTag = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $RepoRoot

if (-not $VersionTag) {
    $cargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
    if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
        $VersionTag = "v" + $Matches[1]
    } else {
        $VersionTag = "v2.0.0"
    }
}
if (-not $VersionTag.StartsWith("v")) {
    $VersionTag = "v$VersionTag"
}
$VersionNum = $VersionTag -replace '^v', ''

$DistDir = Join-Path $RepoRoot "dist-release"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Get-ChildItem -Path $DistDir -File -Filter "omnimouse-*-windows-*" | Remove-Item -Force -ErrorAction SilentlyContinue

$ReleaseExe = Join-Path $RepoRoot "target\release\OmniMouse.exe"
if (-not (Test-Path $ReleaseExe)) {
    throw "Release binary missing at $ReleaseExe. Run 'cargo build --release' first."
}

# 1. Package Portable .exe
$PortableName = "omnimouse-$VersionTag-windows-x64-portable.exe"
$PortableOut = Join-Path $DistDir $PortableName
Copy-Item -Path $ReleaseExe -Destination $PortableOut -Force
Write-Host "Created Windows Portable: $PortableOut" -ForegroundColor Green

# 2. Locate Inno Setup 6 Compiler (ISCC.exe)
$isccCandidates = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source,
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
) | Where-Object { $_ -and (Test-Path $_) }

$Iscc = $isccCandidates | Select-Object -First 1
if (-not $Iscc) {
    throw "Inno Setup 6 (ISCC.exe) not found. Checked PATH, Program Files, and LocalAppData."
}

$SetupBase = "omnimouse-$VersionTag-windows-x64-setup"
$IssPath = Join-Path $PSScriptRoot "OmniMouse.iss"
& $Iscc "/DAppVersion=$VersionNum" "/DOutputFileName=$SetupBase" $IssPath
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup compilation failed with exit code $LASTEXITCODE"
}

$SetupOut = Join-Path $DistDir "$SetupBase.exe"
Write-Host "Created Windows Installer: $SetupOut" -ForegroundColor Green

# 3. Generate SHA256SUMS.txt for local dist-release artifacts (UTF-8 without BOM)
$sumLines = Get-ChildItem -Path $DistDir -File |
    Where-Object { $_.Name -ne "SHA256SUMS.txt" } |
    Sort-Object Name |
    ForEach-Object {
        $h = (Get-FileHash -Path $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$h  $($_.Name)"
    }
[System.IO.File]::WriteAllLines((Join-Path $DistDir "SHA256SUMS.txt"), [string[]]$sumLines, [System.Text.UTF8Encoding]::new($false))
Write-Host "Updated SHA256SUMS.txt in $DistDir" -ForegroundColor Cyan
