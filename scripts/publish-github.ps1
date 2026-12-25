<#
.SYNOPSIS
  Put a published Banada version on the public banada-downloads repository, where
  thomasg.ca's button downloads it.

.DESCRIPTION
  Takes what scripts\release.ps1 built in target\release-artifacts\<version>\, checks the files
  against latest.json, and makes (or completes) the GitHub release v<version> with:
    banada-setup.exe            the same installer under a name that never changes, for
                                .../releases/latest/download/banada-setup.exe
    banada-<version>-setup.exe
    banada-<version>-portable.zip
  First it copies there what installed copies of Banada and Discord read from it, exactly as in
  the version's tag: the pictures for Discord, the two files that deal the cards (Fair games
  links to them) and the licence. Nothing else of the code may go there: that repository is
  public and this one is not meant to be.
  Needs GitHub's command line tool, signed in once: winget install --id GitHub.cli, then
  gh auth login. The version's tag must be in this
  copy of the code. Running it again is safe.

.EXAMPLE
  .\scripts\publish-github.ps1 -Version 0.30.0
#>
param(
    [Parameter(Mandatory = $true)] [string] $Version,
    [string] $Repo = "thomasgraham18/banada-downloads"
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
if (Test-Path $temp) { Remove-Item $temp -Recurse -Force }
New-Item -ItemType Directory -Force $temp | Out-Null

# What the public repository holds, and where from. Only ever these.
$public = [ordered]@{
    "LICENSE"                           = "LICENSE"
    "assets\icon\banada-256.png"        = "assets\icon"
    "assets\icon\banada-walrus-256.png" = "assets\icon"
    "assets\icon\banada-cube-256.png"   = "assets\icon"
    "assets\discord"                    = "assets"
    "assets\buddies\3d"                 = "assets\buddies"
    "core\src\blackjack.rs"             = "dealing"
    "core\src\plinko.rs"                = "dealing"
    "core\src\holdem\deck.rs"           = "dealing\holdem"
}
$zip = Join-Path $temp "files.zip"
$from = Join-Path $temp "files"
$to = Join-Path $temp "repo"
git -C $root archive --format=zip -o $zip "v$Version" -- @($public.Keys | ForEach-Object { $_ -replace '\\', '/' })
if ($LASTEXITCODE -ne 0) { Fail "the public files of v$Version couldn't be read (is its tag here?)" }
Expand-Archive $zip $from -Force
& $gh repo clone $Repo $to -- --quiet --depth 1
if ($LASTEXITCODE -ne 0) { Fail "$Repo couldn't be read. Is gh signed in? (gh auth status)" }
foreach ($what in $public.Keys) {
    $folder = if ($what -eq "LICENSE") { $to } else { Join-Path $to $public[$what] }
    New-Item -ItemType Directory -Force $folder | Out-Null
    Copy-Item (Join-Path $from $what) $folder -Recurse -Force
}
git -C $to add --all
git -C $to diff --cached --quiet
if ($LASTEXITCODE -ne 0) {
    git -C $to commit --quiet -m "The public files of Banada $Version"
    if ($LASTEXITCODE -ne 0) { Fail "the public files couldn't be saved" }
    git -C $to push --quiet origin HEAD
    if ($LASTEXITCODE -ne 0) { Fail "the public files couldn't be sent to $Repo" }
}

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
    & $gh release create "v$Version" $files --repo $Repo --title "Banada $Version" --notes-file $notes
}
if ($LASTEXITCODE -ne 0) { Fail "gh stopped (see above). Is it signed in? (gh auth status)" }
Write-Host "Banada $Version is on $Repo's Releases."
exit 0
