<#
.SYNOPSIS
    Bump versi Cargo.toml, buat git commit + tag vX.Y.Z, lalu push ke origin untuk memicu GitHub Releases.
.EXAMPLE
    .\release.ps1 patch
    .\release.ps1 minor
    .\release.ps1 v2.1.0
#>
param(
    [string]$Target = "patch"
)

$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$CargoPath = Join-Path $Root "Cargo.toml"

function Invoke-Git {
    param([string[]]$GitArgs)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $out = & git -C $Root @GitArgs 2>&1
    $code = $LASTEXITCODE
    $ErrorActionPreference = $prev
    if ($code -ne 0) {
        throw "git $($GitArgs -join ' ') gagal (exit $code): $($out -join ' ')"
    }
    return $out
}

function Test-GitOk {
    param([string[]]$GitArgs)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    & git -C $Root @GitArgs *> $null
    $ok = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = $prev
    return $ok
}

if (-not (Test-Path $CargoPath)) {
    throw "Cargo.toml tidak ditemukan di $Root"
}

$explicitVer = $null
if ($Target -notin @("patch", "minor", "major")) {
    if ($Target -match '^v?(\d+\.\d+\.\d+)$') {
        $explicitVer = $Matches[1]
    } else {
        throw "Argumen tidak valid: '$Target'. Gunakan: patch, minor, major, atau vX.Y.Z"
    }
}

$dirty = & git -C $Root status --porcelain
if ($LASTEXITCODE -ne 0) { throw "Direktori bukan repository git." }
if ($dirty) {
    throw "Working tree belum bersih. Commit atau stash perubahan lebih dulu sebelum rilis."
}

$branch = (Invoke-Git @("rev-parse", "--abbrev-ref", "HEAD")).Trim()
if (-not $branch -or $branch -eq "HEAD") {
    throw "Detached HEAD tidak didukung. Checkout branch terlebih dahulu (mis. main)."
}

if (-not (Test-GitOk @("remote", "get-url", "origin"))) {
    throw "Remote 'origin' belum diatur. Jalankan: git remote add origin <URL-GitHub-Repo>"
}

Invoke-Git @("fetch", "origin", "--tags", "--quiet") | Out-Null

$aheadBehind = (& git -C $Root rev-list --left-right --count "origin/$branch...HEAD" 2>$null)
if ($LASTEXITCODE -eq 0 -and $aheadBehind -match '^(\d+)\s+\d+$') {
    if ([int]$Matches[1] -gt 0) {
        throw "Branch lokal tertinggal $($Matches[1]) commit dari origin/$branch. Jalankan git pull lebih dulu."
    }
}

$cargoRaw = [System.IO.File]::ReadAllText($CargoPath)
if ($cargoRaw -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') {
    throw "Versi semver tidak ditemukan di Cargo.toml"
}
$highest = [version]$Matches[1]

foreach ($tag in (& git -C $Root tag -l "v*.*.*")) {
    if ($tag -match '^v(\d+\.\d+\.\d+)$') {
        $tv = [version]$Matches[1]
        if ($tv -gt $highest) { $highest = $tv }
    }
}

$targetVer = if ($explicitVer) {
    if ([version]$explicitVer -le $highest) {
        throw "Versi target $explicitVer harus lebih tinggi dari versi saat ini ($highest)."
    }
    $explicitVer
} else {
    switch ($Target) {
        "major" { "$($highest.Major + 1).0.0" }
        "minor" { "$($highest.Major).$($highest.Minor + 1).0" }
        "patch" { "$($highest.Major).$($highest.Minor).$($highest.Build + 1)" }
    }
}
$tagName = "v$targetVer"

if (Test-GitOk @("rev-parse", "-q", "--verify", "refs/tags/$tagName")) {
    throw "Tag $tagName sudah ada di repository."
}

$updatedCargo = ([regex]'(?m)^version\s*=\s*"[^"]+"').Replace($cargoRaw, "version = `"$targetVer`"", 1)
[System.IO.File]::WriteAllText($CargoPath, $updatedCargo, (New-Object System.Text.UTF8Encoding($false)))

$LockPath = Join-Path $Root "Cargo.lock"
if ((Test-Path $LockPath) -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $prevErr = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    & cargo update --manifest-path $CargoPath -p OmniMouse --offline *> $null
    $ErrorActionPreference = $prevErr
}

$toStage = @("Cargo.toml")
if (Test-Path $LockPath) { $toStage += "Cargo.lock" }
Invoke-Git (@("add") + $toStage) | Out-Null
Invoke-Git @("commit", "-m", "chore(release): $tagName") | Out-Null
Invoke-Git @("tag", "-a", $tagName, "-m", "Release $tagName") | Out-Null
Invoke-Git @("push", "origin", $branch, "--follow-tags") | Out-Null

Write-Host "Rilis $tagName berhasil dikirim ke origin/$branch!" -ForegroundColor Green
