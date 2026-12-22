<#
.SYNOPSIS
  Build an Banada Panel release and publish it into a feed folder.

.DESCRIPTION
  The standalone server app is released apart from Banada: its own version
  (banada-panel\Cargo.toml), key, installer and update feed.

  1. Reads the version from banada-panel\Cargo.toml.
  2. Builds banada-panel.exe with the feed address (-UpdateUrl) built in.
  3. Builds the installer with Inno Setup 6 (installer\banada-panel.iss).
  4. Builds the portable zip (banada-panel.exe + portable.txt).
  5. Runs `banada-admin release --app banada-panel`, which copies both files into
     <Feed>\app\ under versioned names and writes the signed latest.json.

  Then make a GitHub release on github.com/thomasgraham18/banada-panel tagged
  v<version>, and attach the four files in <Feed>\app\ to it. Installed
  copies look at the newest release (-UpdateUrl, by default
  https://github.com/thomasgraham18/banada-panel/releases/latest/download). The signing
  key is %USERPROFILE%\.banada\banada-panel-release-key: back it up, never share it.

.EXAMPLE
  .\scripts\release-panel.ps1 -Feed X:\banada-panel-feed -Notes .\notes.txt
#>
param(
    [Parameter(Mandatory = $true)] [string] $Feed,
    [Parameter(Mandatory = $true)] [string] $Notes,
    [string] $UpdateUrl = "https://github.com/thomasgraham18/banada-panel/releases/latest/download",
    [string] $Key = ""
)

# Not "Stop": cargo writes progress to stderr, which Windows PowerShell 5.1
# would treat as an error. Every step checks $LASTEXITCODE instead.
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Fail($message) {
    Write-Host "release failed: $message" -ForegroundColor Red
    exit 1
}

# 1. Version and key.
$Version = (Select-String -Path "banada-panel\Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $Version) { Fail "no version in banada-panel\Cargo.toml" }
if (-not $Key) { $Key = Join-Path $env:USERPROFILE ".banada\banada-panel-release-key" }
if (-not (Test-Path $Key)) { Fail "no release key at $Key (make one with banada-admin keygen)" }
if (-not (Test-Path $Notes)) { Fail "no release notes file at $Notes" }
if ($UpdateUrl -notmatch '^https://') { Fail "-UpdateUrl must start with https://" }
Write-Host "Releasing Banada Panel $Version" -ForegroundColor Cyan

# 2. Build. BANADA_PANEL_UPDATE_URL is read at compile time.
# CARGO_TARGET_DIR (a shared build cache) moves where the exes land.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
cargo build --release -p banada-admin --bin banada-admin -j 2
if ($LASTEXITCODE -ne 0) { Fail "cargo build failed" }
$admin = Join-Path $target "release\banada-admin.exe"
$env:BANADA_PANEL_UPDATE_URL = $UpdateUrl
cargo build --release -p banada-panel -j 2
$built = $LASTEXITCODE
Remove-Item Env:BANADA_PANEL_UPDATE_URL -ErrorAction SilentlyContinue
if ($built -ne 0) { Fail "cargo build failed" }
$exe = Join-Path $target "release\banada-panel.exe"

$out = Join-Path $root "target\banada-panel-artifacts\$Version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

# 3. Installer.
$iscc = @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { Fail "Inno Setup 6 is needed: winget install --id JRSoftware.InnoSetup -e --scope user" }
& $iscc "/DAppVersion=$Version" "/DSourceExe=$exe" "/O$out" "/Q" (Join-Path $root "installer\banada-panel.iss")
if ($LASTEXITCODE -ne 0) { Fail "Inno Setup failed" }
$installer = Join-Path $out "banada-panel-$Version-setup.exe"

# 4. Portable zip: banada-panel.exe + portable.txt (the marker that keeps data next to the exe).
$stage = Join-Path $out "portable"
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe $stage
$marker = "This copy of Banada Panel is portable: it keeps its settings in the 'data' folder next to banada-panel.exe.`r`n"
[System.IO.File]::WriteAllText((Join-Path $stage "portable.txt"), $marker, (New-Object System.Text.UTF8Encoding $false))
$portable = Join-Path $out "banada-panel-$Version-portable.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $portable -Force
Remove-Item -Recurse -Force $stage

# 5. Publish into the feed folder (signed latest.json). Refuses a key that
#    doesn't match the public key built into the app.
& $admin release --app banada-panel --site $Feed --version $Version --notes $Notes --installer $installer --portable $portable `
    --key $Key --public-key-file (Join-Path $root "banada-panel\release_pubkey.txt")
if ($LASTEXITCODE -ne 0) { Fail "banada-admin release failed" }

Write-Host ""
Write-Host "Done. Make a GitHub release tagged v$Version on github.com/thomasgraham18/banada-panel" -ForegroundColor Green
Write-Host "and attach the four files in $(Join-Path $Feed 'app'). Installed copies look at $UpdateUrl"
