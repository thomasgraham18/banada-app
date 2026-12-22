<#
.SYNOPSIS
  Put a published Banada version on GitHub Releases, where thomasg.ca's button downloads it.

.DESCRIPTION
  Takes what scripts\release.ps1 built in target\release-artifacts\<version>\, checks the files
  against latest.json, and makes (or completes) the GitHub release v<version> with:
    banada-setup.exe            the same installer under a name that never changes, for
                                .../releases/latest/download/banada-setup.exe
    banada-<version>-setup.exe
    banada-<version>-portable.zip
  Needs GitHub's command line tool, signed in once: winget install --id GitHub.cli, then
  gh auth login. The tag must already be on GitHub. Running it again is safe.

.EXAMPLE
  .\scripts\publish-github.ps1 -Version 0.30.0
#>
param(
    [Parameter(Mandatory = $true)] [string] $Version,
    [string] $Repo = "thomasgraham18/banada-app"
)

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot

function Fail($message) {
    Write-Host "GitHub upload failed: $message" -ForegroundColor Red
    exit 1
}

$gh = (Get-Command gh -ErrorAction SilentlyContinue).Source
if (-not $gh) { $gh = Join-Path $env:ProgramFiles "GitHub CLI\gh.exe" }
if (-not (Test-Path $gh)) { Fail "GitHub's command line tool isn't installed (winget install --id GitHub.cli, then gh auth login)." }

$dir = Join-Path $root "target\release-artifacts\$Version"
$feedFile = Join-Path $dir "latest.json"
if (-not (Test-Path $feedFile)) { Fail "no release files in $dir" }
$feed = Get-Content $feedFile -Raw -Encoding UTF8 | ConvertFrom-Json
if ($feed.version -ne $Version) { Fail "$feedFile is for $($feed.version), not $Version" }
foreach ($part in $feed.installer, $feed.portable) {
    $file = Join-Path $dir $part.file
    if (-not (Test-Path $file)) { Fail "$file is missing" }
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $part.sha256) { Fail "$($part.file) isn't the file that was signed" }
}

$temp = Join-Path $env:TEMP "banada-github-$Version"
New-Item -ItemType Directory -Force $temp | Out-Null
$stable = Join-Path $temp "banada-setup.exe"
Copy-Item (Join-Path $dir $feed.installer.file) $stable -Force
$notes = Join-Path $temp "notes.md"
[System.IO.File]::WriteAllText($notes, $feed.notes, (New-Object System.Text.UTF8Encoding $false))
$files = $stable, (Join-Path $dir $feed.installer.file), (Join-Path $dir $feed.portable.file)

& $gh release view "v$Version" --repo $Repo *> $null
if ($LASTEXITCODE -eq 0) {
    & $gh release upload "v$Version" $files --repo $Repo --clobber
} else {
    # gh keeps the release a draft until every file is up, so the download link never breaks.
    & $gh release create "v$Version" $files --repo $Repo --title "Banada $Version" --notes-file $notes --verify-tag
}
if ($LASTEXITCODE -ne 0) { Fail "gh stopped (see above). Is it signed in? (gh auth status)" }
Write-Host "Banada $Version is on GitHub Releases."
exit 0
