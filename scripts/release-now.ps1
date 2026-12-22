<#
.SYNOPSIS
  One-click release: shows what would ship from origin/main, asks once, then releases it.

.DESCRIPTION
  The owner's desktop shortcut "Release Banada" runs this. It
  1. checks that nothing is half done: the checkout is clean, on main, level with
     GitHub, and no other release is running on this PC;
  2. shows the version, the notes friends will read (both can be changed) and every
     commit since the version that is live now. Closing the window changes nothing.
     The version offered goes by how big the release is (agent.md, "Version numbers");
  3. sets the version, runs the tests and clippy (a failure puts the files back);
  4. commits "Release X", tags vX and pushes both together;
  5. runs scripts\release.ps1, which publishes and updates Banada Admin and the site server;
  6. checks the live downloads, puts the files on GitHub Releases (scripts\publish-github.ps1,
     for the website's Download button), rebuilds Banada Bot if its main has something new, and
     has the bot post the release in Discord (scripts\announce-app.ps1; a failure only warns).

  If it stops after the tag but before publishing, running it again offers to finish
  that same version.

.EXAMPLE
  .\scripts\release-now.ps1 -Preview     # only print what would ship and be posted; changes nothing
.EXAMPLE
  .\scripts\release-now.ps1 -MakeShortcut
#>
param(
    [string] $Site = (Join-Path $env:USERPROFILE "Documents\banada-workspace\site"),
    [string] $Bot = "C:\Repos\01. banada-bot",
    [string] $Live = "https://banadaapp.thomasg.ca",
    [switch] $Preview,
    [switch] $MakeShortcut,
    # For trying the script in a scratch clone: no window, no "press Enter", no Discord post.
    [switch] $Unattended
)

# Not "Stop": git, cargo and docker write progress to stderr. $LASTEXITCODE is checked instead.
$ErrorActionPreference = "Continue"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if ($Unattended -and -not $PSBoundParameters.ContainsKey("Site")) { Write-Host "-Unattended needs a scratch -Site."; exit 1 }
$utf8 = New-Object System.Text.UTF8Encoding $false
$today = Get-Date -Format "yyyy-MM-dd"

function Finish([int] $code) {
    if (-not ($Unattended -or $Preview)) { Write-Host ""; Read-Host "Press Enter to close" | Out-Null }
    exit $code
}
function Stop-Here($message) {
    Write-Host ""
    Write-Host "Stopped: $message" -ForegroundColor Red
    Finish 1
}
function Step($text) { Write-Host ""; Write-Host "== $text" -ForegroundColor Cyan }
function Read-Text($file) { [System.IO.File]::ReadAllText((Join-Path $root $file)) }
function Write-Text($file, $text) { [System.IO.File]::WriteAllText((Join-Path $root $file), $text, $utf8) }

if ($MakeShortcut) {
    $path = Join-Path ([Environment]::GetFolderPath("Desktop")) "Release Banada.lnk"
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $link.TargetPath = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
    $link.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    $link.WorkingDirectory = $root
    $link.IconLocation = Join-Path $root "assets\icon\banada.ico"
    $link.Description = "Shows what would ship, asks once, then releases Banada"
    $link.Save()
    Write-Host "Made $path"
    exit 0
}

# --- 1. Is it safe to start? -------------------------------------------------------------

Write-Host "Checking what is ready to release..." -ForegroundColor Cyan

function Other-Release {
    Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object {
        $_.ProcessId -ne $PID -and (
            $_.Name -eq "ISCC.exe" -or
            ($_.Name -match '^(powershell|pwsh)' -and $_.CommandLine -match '-File\s+\S*.*release(-now)?\.ps1'))
    }
}
function Check-Clean {
    $dirty = @(git status --porcelain)
    if ($LASTEXITCODE -ne 0) { Stop-Here "git can't read $root." }
    if ($dirty.Count) {
        Write-Host ($dirty -join "`n")
        Stop-Here "the files above in $root have changes that aren't committed. Someone may still be working on them. Nothing was changed."
    }
}

if (-not (Test-Path (Join-Path $Site "app\latest.json"))) { Stop-Here "no site at $Site." }
if (Other-Release) { Stop-Here "another release is running on this PC. Wait for it to finish, then try again." }
Check-Clean
if ((git branch --show-current) -ne "main") { Stop-Here "$root is on another branch than main, so someone is working in it. Nothing was changed." }
git fetch --quiet --tags origin main
if ($LASTEXITCODE -ne 0) { Stop-Here "GitHub can't be reached. Nothing was changed." }
if ([int](git rev-list --count "origin/main..HEAD") -gt 0) { Stop-Here "main has commits that aren't on GitHub yet. Push them first. Nothing was changed." }
git merge --quiet --ff-only origin/main
if ($LASTEXITCODE -ne 0) { Stop-Here "main couldn't be brought up to date with GitHub." }
$head = git rev-parse HEAD

# --- 2. What would ship ------------------------------------------------------------------

$liveVersion = (Get-Content (Join-Path $Site "app\latest.json") -Raw -Encoding UTF8 | ConvertFrom-Json).version
$cargoVersion = [regex]::Match((Read-Text "Cargo.toml"), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not (git tag --list "v$liveVersion")) { Stop-Here "the live version is $liveVersion, but there is no tag v$liveVersion to compare with." }

# A version that is tagged but not live: a release that stopped half way.
$resume = $false
if ([version]$cargoVersion -gt [version]$liveVersion) {
    if (-not (git tag --list "v$cargoVersion")) { Stop-Here "main says $cargoVersion, but that version has no tag. Someone may be releasing it right now." }
    $resume = (git rev-parse "v$cargoVersion^{commit}") -eq $head
} elseif ([version]$cargoVersion -lt [version]$liveVersion) {
    Stop-Here "main says $cargoVersion, but $liveVersion is already live."
}

$commits = @(git log --no-merges --format=%s "v$liveVersion..HEAD" | Where-Object { $_ -notmatch '^Release \d' })

function Changelog-Body($name) {
    $m = [regex]::Match((Read-Text "CHANGELOG.md"), "(?ms)^## \[$([regex]::Escape($name))\][^\r\n]*\r?\n(.*?)(?=^## \[|\z)")
    $m.Groups[1].Value.Trim()
}
# Without the "<!-- release: big -->" lines, which are for Release-Size only.
function Changelog-Section($name) { ((Changelog-Body $name) -replace '(?m)^<!--.*?-->[ \t]*\r?\n?', '').Trim() }
# The entries friends would notice: all but "Behind the scenes" and the owner-only tools.
function Friend-Entries($section) {
    $section = $section -replace '(?ms)^### Behind the scenes[^\r\n]*(\r?\n.*?)?(?=^### |\z)', ''
    foreach ($m in [regex]::Matches($section, '(?ms)^- (.*?)(?=^- |^#|\z)')) {
        $text = ($m.Groups[1].Value -replace '\s+', ' ').Trim()
        # "**Buddies page in Banada Admin:** ..." is owner-only; a mention further on isn't.
        $title = [regex]::Match($text, '^\*\*.*?\*\*|^.*?[.!?](?=\s|$)|^.*$').Value
        if ($title -notmatch 'Banada (Admin|Panel|Bot)') { @{ Text = $text; Title = $title } }
    }
}
# The changelog is written for people, commit titles aren't: so the notes are the first
# sentence of each entry, without the owner-only tools. Commit titles if there are none.
function Friend-Notes($section, $titles) {
    $notes = @()
    foreach ($entry in Friend-Entries $section) {
        $text = $entry.Text
        $title = $entry.Title
        # A bold title that is a whole sentence says little alone: take the next one too.
        $count = if ($title -match '[.!?]\*\*$') { 2 } else { 1 }
        $text = $text -replace '\*\*|`', ''
        $notes += "- " + [regex]::Match($text, "^(.*?[.!?](\s+|$)){1,$count}|^.*$").Value.Trim()
    }
    if (-not $notes.Count) { $notes = @($titles | Select-Object -First 12 | ForEach-Object { "- $_" }) }
    $notes -join "`r`n"
}

# The size of a release decides its number: the biggest "<!-- release: ... -->" line under
# [Unreleased], and medium at least when friends get something under "Added".
function Release-Size {
    $sizes = "small", "medium", "big", "1.0"
    $size = 0
    foreach ($m in [regex]::Matches((Changelog-Body "Unreleased"), '(?m)^<!-- release: (small|medium|big|1\.0) -->\s*$')) {
        $size = [Math]::Max($size, [array]::IndexOf($sizes, $m.Groups[1].Value))
    }
    foreach ($m in [regex]::Matches($unreleased, '(?ms)^### Added[^\r\n]*\r?\n(.*?)(?=^### |\z)')) {
        if (@(Friend-Entries $m.Groups[1].Value).Count) { $size = [Math]::Max($size, 1) }
    }
    $sizes[$size]
}
# A version from what was picked or typed in the window, or nothing if it can't be released.
function Typed-Version($text) {
    if ($resume) { return $cargoVersion }
    $m = [regex]::Match($text, '^\s*v?(\d{1,4}\.\d{1,4}\.\d{1,4})(\s|$)')
    if (-not $m.Success) { return }
    $typed = ([version]$m.Groups[1].Value).ToString()
    if ([version]$typed -gt [version]$cargoVersion -and -not (git tag --list "v$typed")) { $typed }
}

$unreleased = Changelog-Section "Unreleased"
if ($resume) {
    $versions = @($cargoVersion)
    $labels = @($cargoVersion)
    $picked = 0
    $notes = Friend-Notes (Changelog-Section $cargoVersion) $commits
} else {
    if (-not $commits.Count) {
        Write-Host "Nothing new: $liveVersion is live and main has no commits since." -ForegroundColor Green
        Finish 0
    }
    $v = [version]$cargoVersion
    $size = Release-Size
    # A small release goes up by one for each entry, noticeable or not.
    $count = [Math]::Max(1, [regex]::Matches($unreleased, '(?m)^- ').Count)
    $changes = if ($count -eq 1) { "1 change" } else { "$count changes" }
    # A big one goes to the next ten. From 0.39 that would look like a medium one, so 0.50.
    $big = [int][Math]::Floor($v.Minor / 10) * 10 + 10
    if ($big -eq $v.Minor + 1) { $big += 10 }
    $versions = @(
        "$($v.Major).$($v.Minor).$($v.Build + $count)",
        "$($v.Major).$($v.Minor + 1).0",
        "$($v.Major).$big.0")
    $labels = @(
        "$($versions[0])   small: fixes and tweaks ($changes)",
        "$($versions[1])   medium: new features",
        "$($versions[2])   big: a new look or feel")
    if ($size -eq "1.0" -and $v.Major -lt 1) {
        $versions += "1.0.0"
        $labels += "1.0.0   Banada 1.0"
    }
    $picked = [Math]::Min([array]::IndexOf(@("small", "medium", "big", "1.0"), $size), $versions.Count - 1)
    $notes = Friend-Notes $unreleased $commits
}

# Banada Bot: a build is tagged banadabot:git-<commit>, so the running one says what it is.
$botPlan = "Banada Bot: not found, left alone"
$botNew = $false
if (Test-Path (Join-Path $Bot "compose.yaml")) {
    git -C $Bot fetch --quiet origin main
    $botHead = git -C $Bot rev-parse --short=7 origin/main
    $running = docker inspect banadabot --format "{{.Image}}" 2>$null
    $built = docker image inspect "banadabot:git-$botHead" --format "{{.Id}}" 2>$null
    if (-not $running) { $botPlan = "Banada Bot: isn't running in Docker, left alone" }
    elseif ($running -eq $built) { $botPlan = "Banada Bot: already up to date" }
    else { $botNew = $true; $botPlan = "Banada Bot: will be rebuilt and restarted ($botHead)" }
}

$what = @("New since $liveVersion, which is live now ($($commits.Count) commits):") +
    @($commits | ForEach-Object { "  - $_" }) +
    @("", "Also updated: the site server, Banada Admin (if it is open: its 'Restart to update')", $botPlan)
if ($resume) { $what = @("$cargoVersion is tagged on GitHub but not live. This publishes it.", "Cancel if Claude is releasing it right now.", "") + $what }

if ($Preview) {
    Write-Host ""
    Write-Host "Version: $($labels[$picked])"
    if ($labels.Count -gt 1) { Write-Host "Choices:`n  $($labels -join "`n  ")" }
    Write-Host "Notes:`n$notes`n"
    Write-Host ($what -join "`n")
    Write-Host ""
    & (Join-Path $PSScriptRoot "announce-app.ps1") -Site $Site -Version $versions[$picked] -Notes $notes -Preview
    Finish 0
}

# --- The one question --------------------------------------------------------------------

function Ask {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    [System.Windows.Forms.Application]::EnableVisualStyles()
    $form = New-Object System.Windows.Forms.Form
    $form.Text = "Release Banada"
    $form.ClientSize = New-Object System.Drawing.Size 720, 610
    $form.StartPosition = "CenterScreen"
    $form.FormBorderStyle = "FixedDialog"
    $form.MaximizeBox = $false
    $form.Font = New-Object System.Drawing.Font "Segoe UI", 10
    $form.Icon = New-Object System.Drawing.Icon (Join-Path $root "assets\icon\banada.ico")

    function Add-Label($text, $y) {
        $l = New-Object System.Windows.Forms.Label
        $l.Text = $text; $l.AutoSize = $true
        $l.Location = New-Object System.Drawing.Point 16, $y
        $form.Controls.Add($l)
    }
    function Add-Box($text, $y, $height, $readOnly) {
        $b = New-Object System.Windows.Forms.TextBox
        $b.Multiline = $true; $b.ScrollBars = "Vertical"; $b.ReadOnly = $readOnly
        $b.Location = New-Object System.Drawing.Point 16, $y
        $b.Size = New-Object System.Drawing.Size 688, $height
        $b.Text = $text
        $form.Controls.Add($b)
        $b
    }
    Add-Label "Version" 18
    $pick = New-Object System.Windows.Forms.ComboBox
    # Another number can be typed over the suggested one.
    $pick.DropDownStyle = if ($resume) { "DropDownList" } else { "DropDown" }
    $pick.Location = New-Object System.Drawing.Point 90, 14
    $pick.Width = 420
    $labels | ForEach-Object { [void]$pick.Items.Add($_) }
    $pick.SelectedIndex = $picked
    $form.Controls.Add($pick)
    Add-Label "What friends will read (you can change it)" 54
    $notesBox = Add-Box $notes 78 190 $false
    Add-Label "What will ship" 280
    [void](Add-Box ($what -join "`r`n") 304 240 $true)

    $no = New-Object System.Windows.Forms.Button
    $no.Text = "Cancel"; $no.DialogResult = "Cancel"
    $no.Location = New-Object System.Drawing.Point 474, 560
    $no.Size = New-Object System.Drawing.Size 100, 34
    $yes = New-Object System.Windows.Forms.Button
    $yes.Text = "Release"
    $yes.Add_Click({
        if (Typed-Version $pick.Text) { $form.DialogResult = "OK" }
        else { [void][System.Windows.Forms.MessageBox]::Show($form, "Type a version like 0.31.0, higher than $cargoVersion and not used before.", "Release Banada") }
    })
    $yes.Location = New-Object System.Drawing.Point 584, 560
    $yes.Size = New-Object System.Drawing.Size 120, 34
    $form.Controls.AddRange(@($no, $yes))
    $form.CancelButton = $no
    # Enter alone must never release: Cancel has the focus.
    $form.ActiveControl = $no
    $form.TopMost = $true

    if ($form.ShowDialog() -ne "OK") { return $null }
    @{ Version = Typed-Version $pick.Text; Notes = $notesBox.Text.Trim() }
}

if ($Unattended) { $answer = @{ Version = $versions[$picked]; Notes = $notes } } else { $answer = Ask }
if (-not $answer) { Write-Host "Cancelled. Nothing was changed."; exit 0 }
if (-not $answer.Notes) { Stop-Here "the notes are empty. Nothing was changed." }
$version = $answer.Version

# The window may have been open for a while.
if (Other-Release) { Stop-Here "another release started meanwhile. Nothing was changed." }
Check-Clean
git fetch --quiet origin main
if ((git rev-parse HEAD) -ne $head -or (git rev-parse origin/main) -ne $head) {
    Stop-Here "main changed while the window was open. Start again to see what is new. Nothing was changed."
}

# --- 3 and 4. Version, checks, commit, tag, push -----------------------------------------

$files = "CHANGELOG.md", "Cargo.toml", "Cargo.lock", "agent.md", "progress.md", "client/content_floor.txt"
$temp = Join-Path $env:TEMP "banada-release-$version"
New-Item -ItemType Directory -Force $temp | Out-Null
$notesFile = Join-Path $temp "notes.txt"
[System.IO.File]::WriteAllText($notesFile, $answer.Notes, $utf8)

# Only ever puts back these files, which were clean before.
function Undo-Version { git restore --staged --worktree -- $files }

if (-not $resume) {
    Step "Setting the version to $version"
    $headline = (($answer.Notes -split "\r?\n" | ForEach-Object { ($_ -replace '^\s*-\s*', '').Trim().TrimEnd('.') } | Where-Object { $_ }) -join "; ")
    # Literal replacements: the text may hold a "$".
    function Swap($file, $pattern, [scriptblock] $with) {
        $text = Read-Text $file
        $m = [regex]::Match($text, $pattern)
        if (-not $m.Success) { Undo-Version; Stop-Here "$file doesn't look as expected, so the version couldn't be set. Nothing was released." }
        Write-Text $file ($text.Substring(0, $m.Index) + (& $with $m) + $text.Substring($m.Index + $m.Length))
    }
    $entry = if ($unreleased) { "" } else { "### Changed`r`n" + (($commits | ForEach-Object { "- $_" }) -join "`r`n") + "`r`n`r`n" }
    Swap "Cargo.toml" '(?m)^version\s*=\s*"[^"]+"' { "version = `"$version`"" }
    Swap "CHANGELOG.md" '(?m)^## \[Unreleased\][^\r\n]*\r?\n(\r?\n)*' { "## [Unreleased]`r`n`r`n## [$version] - $today`r`n`r`n$entry" }
    Swap "agent.md" 'Released: Banada \*\*[^*]+\*\* \([^)]*\)' { "Released: Banada **$version** ($today)" }
    Swap "progress.md" '(?m)^- \*\*Banada (\d[^*]*)\*\* is released \(([^)]*)\):' {
        param($m) "- **Banada $version** is released ($today): $headline.`r`n- $($m.Groups[1].Value) ($($m.Groups[2].Value)):"
    }
    # The new app takes no pack list older than the one on the site now.
    $catalog = Join-Path $Site "catalog.json"
    if (Test-Path $catalog) {
        $issued = (Get-Content $catalog -Raw -Encoding UTF8 | ConvertFrom-Json).issued
        if ($issued -gt 0) { Swap "client/content_floor.txt" '\d+' { "$issued" } }
    }

    Step "Running every test (a few minutes)"
    cargo test --workspace -j 2
    if ($LASTEXITCODE -ne 0) { Undo-Version; Stop-Here "a test failed (see above). Nothing was released, and the files are back as they were." }
    Step "Running clippy"
    cargo clippy --workspace --all-targets -j 2 -- -D warnings
    if ($LASTEXITCODE -ne 0) { Undo-Version; Stop-Here "clippy has a warning or an error (see above). Nothing was released, and the files are back as they were." }

    # Another thread may have edited the checkout during the tests; that must not ship.
    $others = @(git status --porcelain | Where-Object { $files -notcontains $_.Substring(3) })
    if ($others.Count -or (git rev-parse HEAD) -ne $head) {
        Write-Host ($others -join "`n")
        Undo-Version
        Stop-Here "someone changed the checkout during the tests. Nothing was released."
    }

    Step "Committing, tagging and pushing $version"
    $message = Join-Path $temp "commit.txt"
    [System.IO.File]::WriteAllText($message, "Release $version`n`n$headline.`n", $utf8)
    git add -- $files
    git commit --quiet -F $message
    if ($LASTEXITCODE -ne 0) { Undo-Version; Stop-Here "git couldn't commit. Nothing was released." }
    git tag -a "v$version" -m "Banada $version"
    if ($LASTEXITCODE -ne 0) { git reset --quiet --soft $head; Undo-Version; Stop-Here "git couldn't make the tag v$version. Nothing was released." }
    git push --atomic origin main "v$version"
    if ($LASTEXITCODE -ne 0) {
        git tag -d "v$version" | Out-Null
        git reset --quiet --soft $head
        Undo-Version
        Stop-Here "the push to GitHub failed (see above). Nothing was released, and the files are back as they were."
    }
}

# --- 5. Build and publish ----------------------------------------------------------------

Step "Building and publishing $version (about 6 minutes)"
Check-Clean
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "release.ps1") -Site $Site -Notes $notesFile
if ($LASTEXITCODE -ne 0) {
    Stop-Here "$version is tagged on GitHub but NOT published (see above). Friends still get $liveVersion. Click the shortcut again to finish it."
}

# --- 6. Live check and Banada Bot --------------------------------------------------------

$problems = @()
$live_ok = $false
Step "Checking the live downloads"
try {
    $feed = Invoke-RestMethod -UseBasicParsing "$Live/app/latest.json" -Headers @{ "Cache-Control" = "no-cache" } -TimeoutSec 30
    if ($feed.version -ne $version) { throw "the site says $($feed.version)" }
    $ProgressPreference = "SilentlyContinue"
    foreach ($part in $feed.installer, $feed.portable) {
        $copy = Join-Path $temp $part.file
        Invoke-WebRequest -UseBasicParsing "$Live/app/$($part.file)" -OutFile $copy -TimeoutSec 300
        if ((Get-FileHash $copy -Algorithm SHA256).Hash -ne $part.sha256) { throw "$($part.file) isn't the file that was signed" }
        Write-Host "  $($part.file) matches"
        Remove-Item $copy
    }
    $live_ok = $true
} catch { $problems += "The live download check failed: $($_.Exception.Message)" }

# The website's Download button gets the installer from GitHub.
Step "Putting $version on GitHub"
if ($Unattended) { Write-Host "  skipped (-Unattended)" }
else {
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "publish-github.ps1") -Version $version
    if ($LASTEXITCODE -ne 0) { $problems += "The GitHub upload failed (see above), so the website still downloads the version before. Run scripts\publish-github.ps1 -Version $version." }
}

if ($botNew) {
    Step "Updating Banada Bot"
    git -C $Bot merge --quiet --ff-only origin/main
    $ok = $LASTEXITCODE -eq 0 -and (git -C $Bot rev-parse --short=7 HEAD) -eq $botHead
    if ($ok) {
        # The old image stays, to go back to.
        docker tag $running "banadabot:before-$version"
        docker compose --project-directory $Bot up -d --build
        $ok = $LASTEXITCODE -eq 0
    }
    if ($ok) {
        Start-Sleep -Seconds 15
        $ok = (docker inspect banadabot --format "{{.State.Status}} {{.RestartCount}}") -eq "running 0"
    }
    if ($ok) {
        docker tag banadabot:latest "banadabot:git-$botHead"
        Write-Host "  Banada Bot $botHead is running"
    } else { $problems += "Banada Bot wasn't updated properly (see above). The old one is kept as banadabot:before-$version." }
}

# Last, so the bot is the new one. Friends are only told about a download that works, and a
# post that fails is no reason to call the release failed.
if ($live_ok) {
    Step "Telling Discord"
    & (Join-Path $PSScriptRoot "announce-app.ps1") -Site $Site -Version $version -NotesFile $notesFile -Preview:$Unattended
    if ($LASTEXITCODE -ne 0) { Write-Host "  The release itself is fine; post it by hand if you like." -ForegroundColor Yellow }
}

Write-Host ""
if ($problems.Count) {
    Write-Host "Banada $version is published, but:" -ForegroundColor Yellow
    $problems | ForEach-Object { Write-Host "  $_" -ForegroundColor Yellow }
    Finish 1
}
Write-Host "Banada $version is out." -ForegroundColor Green
Finish 0
