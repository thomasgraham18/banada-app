<#
.SYNOPSIS
  Build a Banada release and publish it into a site folder's app/ directory.

.DESCRIPTION
  1. Reads the version from the root Cargo.toml (or -Version).
  2. cargo build --release (client + banada-admin).
  3. Builds the installer with Inno Setup 6 (installer\banada.iss).
  4. Builds the portable zip (banada.exe + portable.txt).
  5. Runs `banada-admin release`, which copies both files into <Site>\app\
     under versioned names and writes the signed latest.json.
  6. Rebuilds the admin GUI for the owner. It is never published: it goes to
     target\release\banada-admin-gui.exe, with a copy and its installer
     (banada-admin-<version>-setup.exe) in target\admin-gui\<version>\,
     outside release-artifacts and the site. When Banada Admin isn't open, the
     installer updates the installed copy right away.

  The files in target\release-artifacts\<version>\ plus latest.json and
  latest.json.sig are exactly what a GitHub release would hold later.

.EXAMPLE
  .\scripts\release.ps1 -Site X:\BanadaSite\site -Notes .\notes.txt
.EXAMPLE
  # A test build that talks to a local server (Cargo.toml version set to 0.2.0-test.2 first).
  # Signed with a separate TEST key (%USERPROFILE%\.banada\test-release-key, made if missing)
  # whose public key is built into that test exe only; the real key never signs a test build.
  .\scripts\release.ps1 -Site .\example-server -Notes .\notes.txt -ServerUrl http://localhost:8000
#>
param(
    [Parameter(Mandatory = $true)] [string] $Site,
    [Parameter(Mandatory = $true)] [string] $Notes,
    [string] $Key = "",
    [string] $Version = "",
    [string] $ServerUrl = "",
    # Where the steps and problems are written for release-now.ps1 and Banada Admin.
    [string] $Events = "",
    # For trial runs: don't install Banada Admin, and restart a test server, not the real one.
    [switch] $NoInstall,
    [string] $ServerTask = "BanadaServer",
    # Without it the release is for the owner's PCs only: published beside the site, into
    # <workspace>\private, which the site server hands to no one else. A test build
    # (-ServerUrl) from release-now.ps1 goes the same way; one run by hand does not.
    [switch] $Everyone,
    # Said by release-now.ps1 for a private release. A caller with -Events that says neither
    # is a release-now.ps1 from before private releases, still running its old text after it
    # updated the checkout: it would go on to put the build on GitHub for everyone.
    [switch] $OwnerOnly
)
$Private = -not $Everyone -and (-not $ServerUrl -or $ServerTask -eq "BanadaServerTest")

# Not "Stop": cargo writes progress to stderr, which Windows PowerShell 5.1
# would treat as an error. Every step checks $LASTEXITCODE instead.
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$script:EventsFile = $Events
. (Join-Path $PSScriptRoot "release-steps.ps1")

function Fail($message) {
    Write-Host "release failed: $message" -ForegroundColor Red
    exit 1
}

if ($Events -and -not $Everyone -and -not $OwnerOnly) {
    Write-Host ""
    Write-Host "The release script updated itself. Run Release Banada again: it finishes on your PCs only." -ForegroundColor Yellow
    Fail "stopped before building, so nothing was published"
}

# 1. Version.
$cargoVersion = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $Version) { $Version = $cargoVersion }
if ($Version -ne $cargoVersion) {
    # The app shows CARGO_PKG_VERSION; a different release version would make it
    # think it's always out of date (or never). Only allowed for test builds
    # whose Cargo.toml was set to the same value.
    Fail "-Version $Version differs from Cargo.toml ($cargoVersion). Set the version in Cargo.toml first."
}
$realKey = Join-Path $env:USERPROFILE ".banada\release-key"
$testKey = Join-Path $env:USERPROFILE ".banada\test-release-key"
if ($ServerUrl) {
    # Test build: never the real key (a signed test build could otherwise reach friends).
    if (-not $Key) { $Key = $testKey }
    if ((Test-Path $Key) -and (Test-Path $realKey) -and
        ((Get-Item $Key).FullName -eq (Get-Item $realKey).FullName)) {
        Fail "test builds (-ServerUrl) must not be signed with the real release key"
    }
} else {
    if (-not $Key) { $Key = $realKey }
}
if (-not (Test-Path $Notes)) { Fail "no release notes file at $Notes" }
Write-Host "Releasing Banada $Version" -ForegroundColor Cyan

Write-Step "build_app"
# Two at a time (low memory) unless release-now.ps1 worked out what this PC can take.
$jobs = if ($env:BANADA_BUILD_JOBS) { $env:BANADA_BUILD_JOBS } else { 2 }
# 2. Build. BANADA_SERVER_URL, BANADA_TEST_PUBKEY and BANADA_TEST_CONTENT_PUBKEY
# are read at compile time.
Remove-Item Env:BANADA_TEST_PUBKEY -ErrorAction SilentlyContinue
Remove-Item Env:BANADA_TEST_CONTENT_PUBKEY -ErrorAction SilentlyContinue
cargo build --release -p banada-admin -j $jobs
if ($LASTEXITCODE -ne 0) { Fail "cargo build failed" }
$admin = Join-Path $root "target\release\banada-admin.exe"
$pubkeyFile = Join-Path $root "client\release_pubkey.txt"
if ($ServerUrl) {
    if (-not (Test-Path $Key)) { & $admin keygen --out $Key | Out-Null }
    $testPub = (& $admin pubkey --key $Key).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $testPub) { Fail "couldn't read the test key at $Key" }
    $env:BANADA_SERVER_URL = $ServerUrl
    $env:BANADA_TEST_PUBKEY = $testPub
    # Test builds trust the test key for content too: sign the test site with
    # `banada-admin sign --site <site> --content-key <this key>`.
    $env:BANADA_TEST_CONTENT_PUBKEY = $testPub
    $pubkeyFile = Join-Path $env:TEMP "banada-test-pubkey.txt"
    [System.IO.File]::WriteAllText($pubkeyFile, $testPub)
} else {
    Remove-Item Env:BANADA_SERVER_URL -ErrorAction SilentlyContinue
}
if (-not (Test-Path $Key)) { Fail "no release key at $Key (make one with banada-admin keygen)" }
cargo build --release -p client -j $jobs
$built = $LASTEXITCODE
Remove-Item Env:BANADA_TEST_PUBKEY -ErrorAction SilentlyContinue
Remove-Item Env:BANADA_TEST_CONTENT_PUBKEY -ErrorAction SilentlyContinue
if ($built -ne 0) { Fail "cargo build failed" }
$exe = Join-Path $root "target\release\banada.exe"

$out = Join-Path $root "target\release-artifacts\$Version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

# 3. Installer.
Write-Step "package"
$iscc = @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    Write-Host "Inno Setup 6 not found; installing it for this user from winget (official package)..."
    winget install --id JRSoftware.InnoSetup -e --scope user
    $iscc = Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"
    if (-not (Test-Path $iscc)) { Fail "Inno Setup 6 is needed: winget install --id JRSoftware.InnoSetup -e --scope user" }
}
& $iscc "/DAppVersion=$Version" "/DSourceExe=$exe" "/O$out" "/Q" (Join-Path $root "installer\banada.iss")
if ($LASTEXITCODE -ne 0) { Fail "Inno Setup failed" }
$installer = Join-Path $out "banada-$Version-setup.exe"

# 4. Portable zip: banada.exe + portable.txt (the marker that keeps data next to the exe).
$stage = Join-Path $out "portable"
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe $stage
Copy-Item (Join-Path $root "installer\portable.txt") $stage
$portable = Join-Path $out "banada-$Version-portable.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $portable -Force
Remove-Item -Recurse -Force $stage

Write-Step "publish"
$publishTo = $Site
if ($Private) {
    & $admin owner-pc --site $Site --this-pc
    if ($LASTEXITCODE -ne 0) { Fail "no PC is marked as yours, so nothing was published" }
    $publishTo = Join-Path (Split-Path -Parent ([System.IO.Path]::GetFullPath($Site))) "private"
}
# 5. Publish into the site (signed latest.json). Refuses a key that doesn't
#    match the public key built into the app.
& $admin release --site $publishTo --version $Version --notes $Notes --installer $installer --portable $portable `
    --key $Key --public-key-file $pubkeyFile
if ($LASTEXITCODE -ne 0) { Fail "banada-admin release failed" }
$audience = if ($Private) { "me" } else { "everyone" }
Write-Mark "published" @{ version = $Version; audience = $audience }

Copy-Item (Join-Path $publishTo "app\latest.json"), (Join-Path $publishTo "app\latest.json.sig") $out

# 6. The admin GUI, for the owner only (never in release-artifacts or the site).
#    It is usually open while releasing (it serves the site), and Windows won't
#    overwrite a running exe but will rename it: move it aside first. The GUI
#    keeps running from the old file until it is restarted. A failure here
#    doesn't undo the release, which is already published.
Write-Step "build_admin"
$guiExe = Join-Path $root "target\release\banada-admin-gui.exe"
$guiOld = Join-Path $root "target\release\banada-admin-gui.old.exe"
if (Test-Path $guiExe) {
    Remove-Item $guiOld -Force -ErrorAction SilentlyContinue
    Rename-Item $guiExe "banada-admin-gui.old.exe" -ErrorAction SilentlyContinue
}
cargo build --release -p banada-admin-gui -j $jobs
if ($LASTEXITCODE -eq 0) {
    $guiOut = Join-Path $root "target\admin-gui\$Version"
    New-Item -ItemType Directory -Force $guiOut | Out-Null
    Copy-Item $guiExe $guiOut -Force
    Write-Host "Admin GUI (yours only, not published): $guiExe" -ForegroundColor Green
    Write-Host "  copy kept in $guiOut."

    # Its installer, beside the copy (never on the site). repo.txt tells the
    # installed tool where this repository is, for its next update and the
    # Release button.
    $repoFile = Join-Path $guiOut "repo.txt"
    [System.IO.File]::WriteAllText($repoFile, $root, (New-Object System.Text.UTF8Encoding $false))
    & $iscc "/DAppVersion=$Version" "/DSourceExe=$guiExe" "/DRepoFile=$repoFile" "/O$guiOut" "/Q" (Join-Path $root "installer\banada-admin.iss")
    $guiSetup = Join-Path $guiOut "banada-admin-$Version-setup.exe"
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $guiSetup)) {
        Write-Host "The release is published, but Banada Admin's installer didn't build." -ForegroundColor Yellow
        Write-Problem "admin_build" "The release is out, but Banada Admin's installer didn't build."
    } else {
        # Update the installed Banada Admin now, unless it is open (it may be
        # running the Minecraft server, or this release): then its own
        # "Restart to update" banner runs the same installer.
        $installed = Join-Path $env:LOCALAPPDATA "Programs\Banada Admin\banada-admin-gui.exe"
        $open = Get-Process banada-admin-gui -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -and ($_.Path -ieq $installed) }
        if ($NoInstall) {
            Write-Host "Banada Admin was not installed (a trial run)." -ForegroundColor Green
        } elseif ($open) {
            Write-Host "Banada Admin is open: use its 'Restart to update' to move to $Version." -ForegroundColor Green
        } else {
            $p = Start-Process $guiSetup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCLOSEAPPLICATIONS" -Wait -PassThru
            if ($p.ExitCode -eq 0) {
                Write-Host "Banada Admin $Version is installed (Start menu and desktop)." -ForegroundColor Green
            } else {
                Write-Host "Banada Admin's installer stopped (exit $($p.ExitCode)). Run it by hand: $guiSetup" -ForegroundColor Yellow
            }
        }
    }
} else {
    Write-Host "The release is published, but the admin GUI didn't build. Run: cargo build --release -p banada-admin-gui" -ForegroundColor Yellow
    Write-Problem "admin_build" "The release is out, but Banada Admin didn't build. Run: cargo build --release -p banada-admin-gui"
}

# 7. The standalone server (banada-server.exe), if it is installed on this PC:
#    swap in the freshly built exe and restart it. A failure here doesn't undo
#    the release. First-time setup: .\scripts\install-server.ps1 -Site <site>
$serverExe = Join-Path $root "target\release\banada-server.exe"
if ((Get-Command Get-ScheduledTask -ErrorAction SilentlyContinue) -and (Get-ScheduledTask -TaskName $ServerTask -ErrorAction SilentlyContinue) -and (Test-Path $serverExe)) {
    Write-Step "server"
    try { & (Join-Path $PSScriptRoot "install-server.ps1") -Exe $serverExe -TaskName $ServerTask } catch { Write-Host $_ -ForegroundColor Red; $global:LASTEXITCODE = 1 }
    if ($LASTEXITCODE -ne 0) {
        Write-Host "The release is published, but the server didn't restart. Run .\scripts\install-server.ps1" -ForegroundColor Yellow
        Write-Problem "server" "The release is out, but the site server didn't restart. Run scripts\install-server.ps1."
    } else {
        Write-Mark "server_ok"
    }
}

Write-Host ""
Write-Host "Done. Artifacts (also what a GitHub release would hold): $out" -ForegroundColor Green
