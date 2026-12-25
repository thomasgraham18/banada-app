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

  A release goes to the owner's PCs only unless he picks everyone (-Audience "me", the
  default): it is published into <workspace>\private, which the site server hands to his
  PCs alone, and GitHub, the bot and Discord are left out. -Audience "promote" then gives
  everyone that very build (the same signed files) and does the steps left out.

  Banada Admin's Release card runs this same script, without a window, one -Admin step at a
  time. Each run has a folder (-RunDir): "plan" writes plan.json there (what would ship and
  the versions offered), the owner confirms in Admin, Admin writes request.json, "run" reads
  it and releases exactly that, or stops if anything changed. events.jsonl says how it is
  going. "undo" puts the files back after a run that was cut off before it committed, and
  "finish" redoes what is left after publishing.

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
    [switch] $Unattended,
    [ValidateSet("", "plan", "run", "undo", "finish")] [string] $Admin = "",
    [string] $RunDir = "",
    # For trying a whole release in a scratch clone: a test key, no GitHub, bot or Discord,
    # nothing installed. Needs a scratch -Site and a -Live on this PC.
    [switch] $Scratch,
    # A full release this once: tests, clippy and the fully optimised build.
    [switch] $Full,
    # Who gets it: "me" (the owner's PCs only), "everyone", or "promote" (give everyone the
    # private release). The window and Admin ask; this is what they start from.
    [ValidateSet("me", "everyone", "promote")] [string] $Audience = "me"
)

# THE ONE SWITCH. $false (the owner, 2026-12-22, while Banada is in development): releases
# leave out the tests and clippy and build without link-time optimisation, which is much
# faster and a somewhat bigger download. $true brings the full release back. Signing, the
# checks of the live download and the Discord post are the same either way.
$FullReleases = $false

# Not "Stop": git, cargo and docker write progress to stderr. $LASTEXITCODE is checked instead.
$ErrorActionPreference = "Continue"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if ($Unattended -and -not $PSBoundParameters.ContainsKey("Site")) { Write-Host "-Unattended needs a scratch -Site."; exit 1 }
if ($Admin -and ($Unattended -or $Preview -or $MakeShortcut)) { Write-Host "-Admin goes by itself."; exit 1 }
if ($Admin -and -not (Test-Path $RunDir -PathType Container)) { Write-Host "-Admin needs the folder of its run (-RunDir)."; exit 1 }
# release.ps1 looks for what it built in the repository's own target folder.
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
$fast = -not ($Full -or $FullReleases)
# How release.ps1 builds. Unset, Cargo.toml's own release profile and two jobs apply.
foreach ($name in "CARGO_PROFILE_RELEASE_LTO", "CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "CARGO_PROFILE_RELEASE_INCREMENTAL", "BANADA_BUILD_JOBS") {
    Remove-Item "Env:$name" -ErrorAction SilentlyContinue
}
. (Join-Path $PSScriptRoot "release-steps.ps1")
if ($Admin) {
    $RunDir = (Resolve-Path $RunDir).Path
    $script:EventsFile = Join-Path $RunDir "events.jsonl"
    # No window to ask in: anything that would prompt fails instead.
    $env:GIT_TERMINAL_PROMPT = "0"
    $env:GCM_INTERACTIVE = "never"
    $env:GH_PROMPT_DISABLED = "1"
}
$utf8 = New-Object System.Text.UTF8Encoding $false
$today = Get-Date -Format "yyyy-MM-dd"
$private = Join-Path (Split-Path -Parent ([System.IO.Path]::GetFullPath($Site))) "private"
function Feed-Version($folder) {
    $feed = Join-Path $folder "app\latest.json"
    if (Test-Path $feed) { (Get-Content $feed -Raw -Encoding UTF8 | ConvertFrom-Json).version }
}

function Finish([int] $code) {
    if (-not ($Unattended -or $Preview -or $Admin)) { Write-Host ""; Read-Host "Press Enter to close" | Out-Null }
    exit $code
}
function End-Run([string] $result, [string] $code, [string] $text) {
    if ($Admin) { Write-Event "end" @{ result = $result; code = $code; text = $text } }
}
function Stop-Here($message, [string] $code = "") {
    Write-Host ""
    Write-Host "Stopped: $message" -ForegroundColor Red
    End-Run "stopped" $code $message
    Finish 1
}
function Step($text, [string] $id = "") { Write-Host ""; Write-Host "== $text" -ForegroundColor Cyan; if ($id) { Write-Step $id } }
# Admin must always hear how a run ended, also when the script itself breaks.
# Set while the version files are being edited.
$script:setting = $false
trap {
    Write-Host $_ -ForegroundColor Red
    if ($script:setting) { Undo-Version }
    End-Run "stopped" "script" "The release script broke: $($_.Exception.Message)"
    Finish 1
}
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

if ($Scratch) {
    if (-not $PSBoundParameters.ContainsKey("Site") -or -not $PSBoundParameters.ContainsKey("Live")) { Stop-Here "-Scratch needs its own -Site and -Live." }
    if ($Live -notmatch '^http://(127\.0\.0\.1|localhost)(:\d+)?$') { Stop-Here "-Scratch needs a -Live on this PC (http://127.0.0.1:<port>)." }
    foreach ($url in @(git remote get-url origin) + @(git remote get-url --push --all origin)) {
        if (-not (Test-Path "$url")) { Stop-Here "-Scratch wants a clone whose origin is a folder on this PC." }
    }
    if ($Live -match ':8787$') { Stop-Here "-Scratch refuses port 8787, the real site's server." }
    if (Get-Command Get-ScheduledTask -ErrorAction SilentlyContinue) {
        $served = (Get-ScheduledTask -TaskName "BanadaServer" -ErrorAction SilentlyContinue).Actions.Arguments
        if ("$served" -match '--site "([^"]+)"' -and [System.IO.Path]::GetFullPath($Site).TrimEnd('\') -ieq [System.IO.Path]::GetFullPath($Matches[1]).TrimEnd('\')) {
            Stop-Here "-Scratch refuses the folder the real site server serves."
        }
    }
    $real = Join-Path $env:USERPROFILE "Documents\banada-workspace"
    if ([System.IO.Path]::GetFullPath($Site).StartsWith([System.IO.Path]::GetFullPath($real), [StringComparison]::OrdinalIgnoreCase)) {
        Stop-Here "-Scratch refuses the real workspace."
    }
}
# A run's events are written once: a request is never used twice.
if ($Admin -eq "run") {
    try { [System.IO.File]::Open($script:EventsFile, "CreateNew").Close() }
    catch { Write-Host "This run was already started."; exit 1 }
}
function Start-Event { if ($Admin) { Write-Event "start" @{ run = (Split-Path -Leaf $RunDir); mode = $Admin } } }

# One release at a time on this PC, however it was started. Held until this process ends.
if (-not $Preview) {
    $owner = if ($Admin) { Split-Path -Leaf $RunDir } else { "shortcut" }
    $releaseLock = Lock-Release $root $owner
    if (-not $releaseLock) {
        # An undo or finish shares its file with the run that may be holding the lock.
        if ($Admin -eq "undo" -or $Admin -eq "finish") { Write-Host "Another release is running."; exit 1 }
        Start-Event
        Stop-Here "another release is running on this PC. Wait for it to finish, then try again." "busy"
    }
}
Start-Event

# --- undo and finish: what a cut-off run left behind -------------------------------------

$files = "CHANGELOG.md", "Cargo.toml", "Cargo.lock", "agent.md", "progress.md", "client/content_floor.txt"

function Read-Events {
    if (-not (Test-Path $script:EventsFile)) { return }
    foreach ($line in [System.IO.File]::ReadAllLines($script:EventsFile)) {
        try { ConvertFrom-Json $line } catch { }
    }
}

if ($Admin -eq "undo") {
    $mark = @(Read-Events | Where-Object { $_.event -eq "mark" -and $_.id -eq "files_set" })[-1]
    if (-not $mark) { End-Run "done" "" "That release hadn't changed any files."; exit 0 }
    $started = "$($mark.data.head)"
    if ((git rev-parse HEAD) -ne $started) {
        Stop-Here "$root has commits made after that release started (perhaps its own `"Release`" commit, not pushed). Nothing was changed: look at it with git log."
    }
    $dirty = @(git status --porcelain | ForEach-Object { $_.Substring(3) })
    $others = @($dirty | Where-Object { $files -notcontains $_ })
    # Cargo rewrites Cargo.lock by itself.
    $edited = @($dirty | Where-Object { $files -contains $_ -and $_ -ne "Cargo.lock" } | Where-Object {
        $was = $mark.data.hashes.$_
        -not $was -or (Get-FileHash (Join-Path $root $_) -Algorithm SHA256).Hash -ne $was
    })
    # Cargo only rewrites it along with a version change.
    if ($dirty -contains "Cargo.lock" -and $dirty -notcontains "Cargo.toml") { $edited += "Cargo.lock" }
    if ($others.Count -or $edited.Count) {
        Stop-Here "these files were changed by someone else since, so nothing was put back: $(($others + $edited) -join ', ')"
    }
    git restore --staged --worktree -- $files
    if ($LASTEXITCODE -ne 0) { Stop-Here "git couldn't put the files back." }
    Write-Mark "files_back"
    End-Run "done" "" "The files are back as they were. Nothing was released."
    exit 0
}

$problems = @()
function Add-Problem([string] $id, [string] $text) {
    $script:problems += $text
    Write-Problem $id $text
}

# The live download check, and the website's copy on GitHub.
function Check-Live($version, $temp) {
    Step "Checking the live downloads" "live"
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
        Write-Mark "live_ok"
        return $true
    } catch {
        Add-Problem "live" "The live download check failed: $($_.Exception.Message)"
        return $false
    }
}
# A private release: the files are what was signed, everyone else is still offered what
# they had, and this PC is offered the new one.
function Check-Private($version, $public) {
    Step "Checking that only your PCs are offered it" "live"
    try {
        $feed = Get-Content (Join-Path $private "app\latest.json") -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($feed.version -ne $version) { throw "the private folder says $($feed.version)" }
        foreach ($part in $feed.installer, $feed.portable) {
            if ((Get-FileHash (Join-Path $private "app\$($part.file)") -Algorithm SHA256).Hash -ne $part.sha256) { throw "$($part.file) isn't the file that was signed" }
        }
        $all = Invoke-RestMethod -UseBasicParsing "$Live/app/latest.json" -Headers @{ "Cache-Control" = "no-cache" } -TimeoutSec 30
        if ($all.version -ne $public) { throw "everyone else is offered $($all.version) instead of $public" }
        $settings = Join-Path $env:LOCALAPPDATA "BanadaMods\settings.json"
        if (-not $Scratch -and (Test-Path $settings)) {
            $id = (Get-Content $settings -Raw -Encoding UTF8 | ConvertFrom-Json).install_id
            $mine = Invoke-RestMethod -UseBasicParsing "$Live/app/latest.json" -Headers @{ "Cache-Control" = "no-cache"; "X-Banada-Id" = $id } -TimeoutSec 30
            if ($mine.version -ne $version) { throw "this PC is still offered $($mine.version): the site server may not have restarted" }
        }
        Write-Mark "live_ok"
        return $true
    } catch {
        Add-Problem "live" "The check of the private release failed: $($_.Exception.Message)"
        return $false
    }
}
# The website's Download button gets the installer from GitHub.
function Publish-GitHub($version) {
    Step "Putting $version on GitHub" "github"
    if ($Unattended -or $Scratch) { Write-Host "  skipped (a trial run)"; return }
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "publish-github.ps1") -Version $version | Tee-Object -Variable said | Out-Host
    if ($LASTEXITCODE -ne 0) {
        $why = @($said | ForEach-Object { "$_" } | Where-Object { $_ -match '^GitHub upload failed: ' })[-1] -replace '^GitHub upload failed: ', ''
        if ($why) { $why = " ($why)" }
        Add-Problem "github" "The GitHub upload failed$why, so the website still downloads the version before."
        Write-Host "  To try it by hand: scripts\publish-github.ps1 -Version $version"
    } else { Write-Mark "github_done" }
}

function Tell-Discord($version, $notesFile) {
    Step "Telling Discord" "discord"
    & (Join-Path $PSScriptRoot "announce-app.ps1") -Site $Site -Version $version -NotesFile $notesFile -Preview:($Unattended -or $Scratch)
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  The release itself is fine; post it by hand if you like." -ForegroundColor Yellow
        if ($Admin) { Write-Problem "discord" "Banada Bot didn't post the release in Discord. Post it by hand if you like." }
    } else { Write-Mark "discord_done" }
}

# Only for a release everyone gets: friends see what the bot does.
function Update-Bot {
    if ($botNew) {
        Step "Updating Banada Bot" "bot"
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
            Write-Mark "bot_done"
            # Discord only learns of a new or changed slash command from this.
            docker compose --project-directory $Bot exec -T banadabot npm run deploy
            if ($LASTEXITCODE -ne 0) { Add-Problem "bot" "Banada Bot is running, but its slash commands weren't registered. In $Bot run: docker compose exec banadabot npm run deploy" }
        } else { Add-Problem "bot" "Banada Bot wasn't updated properly (see above). The old one is kept as banadabot:before-$version." }
    }
}

if ($Admin -eq "finish") {
    $start = @(Read-Events | Where-Object { $_.event -eq "mark" -and $_.id -eq "published" })[-1]
    if (-not $start) { Stop-Here "that release never got as far as publishing. Check what's new and release again." }
    $version = "$($start.data.version)"
    $toAll = "$($start.data.audience)" -ne "me"
    $liveVersion = Feed-Version $(if ($toAll) { $Site } else { $private })
    if ($liveVersion -ne $version) { Stop-Here "the site is at $liveVersion now, not $version. Nothing was changed." "moved_on" }
    $temp = Join-Path $env:TEMP "banada-release-$version"
    New-Item -ItemType Directory -Force $temp | Out-Null

    # What all the attempts so far left undone: a later one never forgets a failure.
    $events = @(Read-Events)
    $reached = @($events | Where-Object { $_.event -eq "step" } | ForEach-Object { $_.id })
    function Has-Mark([string] $id) { @($events | Where-Object { $_.event -eq "mark" -and $_.id -eq $id }).Count -gt 0 }
    function Problem-Of([string] $id) { @($events | Where-Object { $_.event -eq "problem" -and $_.id -eq $id })[-1] }
    # Cut off inside release.ps1: nothing after publishing is known to have happened.
    $cutShort = -not ($reached -contains "live")

    $serverPending = $cutShort
    foreach ($event in $events) {
        if ($event.event -eq "problem" -and $event.id -eq "server") { $serverPending = $true }
        if ($event.event -eq "mark" -and $event.id -eq "server_ok") { $serverPending = $false }
    }
    $serverExe = Join-Path $root "target\release\banada-server.exe"
    $task = if ($Scratch) { "BanadaServerTest" } else { "BanadaServer" }
    if ($serverPending -and (Get-Command Get-ScheduledTask -ErrorAction SilentlyContinue) -and
        (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) -and (Test-Path $serverExe)) {
        Step "Updating the site server" "server"
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install-server.ps1") -Exe $serverExe -TaskName $task | Out-Host
        if ($LASTEXITCODE -ne 0) { Add-Problem "server" "The site server didn't restart." } else { Write-Mark "server_ok" }
    }
    $live_ok = $true
    if (-not (Has-Mark "live_ok")) {
        $live_ok = if ($toAll) { Check-Live $version $temp } else { Check-Private $version (Feed-Version $Site) }
    }
    if ($toAll -and -not (Has-Mark "github_done")) { Publish-GitHub $version }

    # These can't be redone from here (or could post twice), so they stay said.
    foreach ($id in "admin_build", "bot", "discord") {
        $was = Problem-Of $id
        if ($was) { Add-Problem $id "$($was.text)" }
    }
    if ($cutShort -and -not (Problem-Of "admin_build")) { Add-Problem "admin_build" "Banada Admin may not have been built. Run: cargo build --release -p banada-admin-gui" }
    if ($reached -contains "bot" -and -not (Has-Mark "bot_done") -and -not (Problem-Of "bot")) { Add-Problem "bot" "Banada Bot may not have been updated." }

    # Friends weren't told yet because the download didn't check out then.
    if ($live_ok -and $reached -contains "discord" -and -not (Has-Mark "discord_done") -and -not (Problem-Of "discord")) {
        Add-Problem "discord" "The release may not have been posted in Discord. Have a look there."
    }
    if ($toAll -and $live_ok -and -not ($reached -contains "discord")) {
        $request = Join-Path $RunDir "request.json"
        if (Test-Path $request) {
            $notesFile = Join-Path $temp "notes.txt"
            [System.IO.File]::WriteAllText($notesFile, "$(([System.IO.File]::ReadAllText($request, $utf8) | ConvertFrom-Json).notes)", $utf8)
            Tell-Discord $version $notesFile
        }
    }
    if ($problems.Count) { End-Run "problems" "" "Banada $version is out, but not everything worked." }
    else { End-Run "done" "" "Banada $version is out." }
    exit 0
}

# --- 1. Is it safe to start? -------------------------------------------------------------

Write-Host "Checking what is ready to release..." -ForegroundColor Cyan

function Other-Release {
    # Not there on Linux, where scripts/test_release.py runs this.
    if (-not (Get-Command Get-CimInstance -ErrorAction SilentlyContinue)) { return }
    Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object {
        $_.ProcessId -ne $PID -and (
            $_.Name -eq "ISCC.exe" -or
            ($_.Name -match '^(powershell|pwsh)' -and $_.CommandLine -match '-File\s+\S*.*release(-now)?\.ps1'))
    }
}
function Check-Clean {
    $dirty = @(git status --porcelain)
    if ($LASTEXITCODE -ne 0) { Stop-Here "git can't read $root." }
    # Cargo rewrites Cargo.lock by itself when it builds. A change to it alone is nobody's work.
    if ($dirty.Count -eq 1 -and $dirty[0] -match '^ M Cargo\.lock$') {
        git restore -- Cargo.lock
        $dirty = @(git status --porcelain)
    }
    if ($dirty.Count) {
        Write-Host ($dirty -join "`n")
        Stop-Here "these files in $root have changes that aren't committed: $(($dirty | ForEach-Object { $_.Substring(3) }) -join ', '). Someone may still be working on them. Nothing was changed." "dirty"
    }
}

if ($Admin) {
    Write-Step "check"
    $redirected = Folder-Redirected-To $env:LOCALAPPDATA
    if ($redirected) { Stop-Here "Banada Admin was opened from inside another app, so new files would land in that app's private folder. Close it, open it from the Start menu, then release." "redirected" }
}
if (-not (Test-Path (Join-Path $Site "app\latest.json"))) { Stop-Here "no site at $Site." }
if (Other-Release) { Stop-Here "another release is running on this PC. Wait for it to finish, then try again." "busy" }
Check-Clean
if ((git branch --show-current) -ne "main") { Stop-Here "$root is on another branch than main, so someone is working in it. Nothing was changed." }
git fetch --quiet --tags origin main
if ($LASTEXITCODE -ne 0) { Stop-Here "GitHub can't be reached. Nothing was changed." }
if ([int](git rev-list --count "origin/main..HEAD") -gt 0) { Stop-Here "main has commits that aren't on GitHub yet. Push them first. Nothing was changed." }
git merge --quiet --ff-only origin/main
if ($LASTEXITCODE -ne 0) { Stop-Here "main couldn't be brought up to date with GitHub." }
$head = git rev-parse HEAD

# --- 2. What would ship ------------------------------------------------------------------

# What everyone has, and what only the owner's PCs have on top of it, if anything.
$publicVersion = Feed-Version $Site
$pending = Feed-Version $private
if ($pending -and [version]$pending -le [version]$publicVersion) { $pending = $null }
# The newest version built: what main is compared with.
$liveVersion = if ($pending) { $pending } else { $publicVersion }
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
# Friends read about everything since what they have, private releases included.
function Since-Public {
    $names = [regex]::Matches((Read-Text "CHANGELOG.md"), '(?m)^## \[(\d+\.\d+\.\d+)\]') | ForEach-Object { $_.Groups[1].Value } |
        Where-Object { [version]$_ -gt [version]$publicVersion }
    (@("Unreleased") + @($names) | ForEach-Object { Changelog-Section $_ } | Where-Object { $_ }) -join "`r`n`r`n"
}
# The end of a sentence: not the full stop of "Mr. Walrus".
$sentenceEnd = '(?<!\bMr)(?<!\bMrs)(?<!\bMs)(?<!\bDr)[.!?]'
# The entries friends would notice: all but "Behind the scenes" and the owner-only tools.
function Friend-Entries($section) {
    $section = $section -replace '(?ms)^### Behind the scenes[^\r\n]*(\r?\n.*?)?(?=^### |\z)', ''
    foreach ($m in [regex]::Matches($section, '(?ms)^- (.*?)(?=^- |^#|\z)')) {
        $text = ($m.Groups[1].Value -replace '\s+', ' ').Trim()
        # "**Buddies page in Banada Admin:** ..." is owner-only; a mention further on isn't.
        $title = [regex]::Match($text, "^\*\*.*?\*\*|^.*?$sentenceEnd(?=\s|`$)|^.*`$").Value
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
        $notes += "- " + [regex]::Match($text, "^(.*?$sentenceEnd(\s+|$)){1,$count}|^.*$").Value.Trim()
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
    $notes = Friend-Notes (Since-Public) $commits
} else {
    if (-not $commits.Count -and -not $pending) {
        Write-Host "Nothing new: $liveVersion is live and main has no commits since." -ForegroundColor Green
        End-Run "nothing" "" "Nothing new. $liveVersion is live."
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
    # "<!-- release: 0.45.0 -->": the owner named the number. It takes the big one's place.
    $named = [regex]::Match((Changelog-Body "Unreleased"), '(?m)^<!-- release: (\d+\.\d+\.\d+) -->\s*$').Groups[1].Value
    if ($named -and (Typed-Version $named)) {
        $versions[2] = Typed-Version $named
        $labels[2] = "$($versions[2])   big: a new look or feel"
        $picked = 2
    }
    $notes = Friend-Notes (Since-Public) $commits
    if (-not $commits.Count) {
        # Nothing new to build: all that is left is to give the private release to everyone.
        $versions = @($pending)
        $labels = @("$pending   on your PCs now")
        $picked = 0
        # With nobody to ask, only an explicit "promote" may give it out.
        if ($Unattended -and $Audience -ne "promote") {
            Write-Host "Nothing new to build. $pending is on the owner's PCs only."
            Finish 0
        }
        $Audience = "promote"
    }
}
# The notes of the private release are signed into it: promoting shows those.
$pendingNotes = ""
if ($pending) { $pendingNotes = "$((Get-Content (Join-Path $private "app\latest.json") -Raw -Encoding UTF8 | ConvertFrom-Json).notes)" -replace "`r?`n", "`r`n" }
if ($Audience -eq "promote" -and -not $pending) { Stop-Here "there is no private release to give to everyone." }

# The sounds that may not lie in the repository are packed into the build from a
# folder of this PC (client\build.rs). Without them it builds all the same, silent:
# so a build from here starts only with every one of client\sounds.txt there.
if ($commits.Count -and (-not $Scratch -or $env:BANADA_SOUNDS)) {
    $sounds = if ($env:BANADA_SOUNDS) { $env:BANADA_SOUNDS } else { Join-Path $env:USERPROFILE "Documents\banada-workspace\sounds" }
    $listed = @(Get-Content (Join-Path $root "client\sounds.txt") | Where-Object { $_ -and -not $_.StartsWith("#") })
    $missing = @($listed | Where-Object { -not (Test-Path (Join-Path $sounds $_) -PathType Leaf) })
    if ($missing.Count) {
        $few = ($missing | Select-Object -First 3) -join ", "
        Stop-Here "$($missing.Count) of the $($listed.Count) sounds are missing from $sounds (for example $few), so this release would be silent there. Put them back, or ask Claude to. Nothing was changed." "sounds"
    }
    # And without a recording that was taken out for good. The build refuses it too, but only after a while.
    foreach ($line in @(Get-Content (Join-Path $root "client\old-sounds.txt") | Where-Object { $_ -and -not $_.StartsWith("#") })) {
        $sum, $file, $why = $line -split " ", 3
        $path = Join-Path $sounds $file
        if ((Test-Path $path -PathType Leaf) -and (Get-FileHash $path -Algorithm SHA256).Hash -eq $sum) {
            Stop-Here "$path is $why, and may not go out again. Put the new recording in its place, or ask Claude to. Nothing was changed." "sounds"
        }
    }
}

# Banada Bot: a build is tagged banadabot:git-<commit>, so the running one says what it is.
$botPlan = "Banada Bot: not found, left alone"
$botNew = $false
if (-not $Scratch -and (Test-Path (Join-Path $Bot "compose.yaml"))) {
    git -C $Bot fetch --quiet origin main
    $botHead = git -C $Bot rev-parse --short=7 origin/main
    $running = docker inspect banadabot --format "{{.Image}}" 2>$null
    $built = docker image inspect "banadabot:git-$botHead" --format "{{.Id}}" 2>$null
    if (-not $running) { $botPlan = "Banada Bot: isn't running in Docker, left alone" }
    elseif ($running -eq $built) { $botPlan = "Banada Bot: already up to date" }
    else { $botNew = $true; $botPlan = "Banada Bot: will be rebuilt and restarted ($botHead)" }
}

# Looked at now, not found out at the upload after everything is built. (Tested-On-GitHub
# asks through gh too; without it the tests simply run here.)
$ghWarning = ""
if (-not $Scratch -or $env:BANADA_CHECK_GH) {
    $gh = (Get-Command gh -ErrorAction SilentlyContinue).Source
    if (-not $gh) { $gh = "$env:ProgramFiles\GitHub CLI\gh.exe" }
    $signedIn = $false
    if (Test-Path $gh) { & $gh auth status *> $null; $signedIn = $LASTEXITCODE -eq 0 }
    if (-not $signedIn) { $ghWarning = "GitHub's command line tool isn't signed in, so the website would keep downloading the version before. To fix it first, run: gh auth login" }
}

$what = @("New since $liveVersion, which is live now ($($commits.Count) commits):") +
    @($commits | ForEach-Object { "  - $_" }) +
    @("", "Also updated: the site server, Banada Admin (if it is open: its 'Restart to update')", "$botPlan (only when everyone gets it)")
if ($resume) { $what = @("$cargoVersion is tagged on GitHub but not live. This publishes it.", "Cancel if Claude is releasing it right now.", "") + $what }
if ($fast) { $what = @("Development release: no tests or clippy.", "") + $what }
if ($ghWarning) {
    Write-Host "WARNING: $ghWarning" -ForegroundColor Yellow
    $what = @("WARNING: $ghWarning", "") + $what
}

if ($pending) { $what = @("$pending is on your PCs only; everyone else has $publicVersion.", "") + $what }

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

if ($Admin -eq "plan") {
    $warnings = @()
    # Better to find these out now than half way through.
    git push --dry-run --quiet origin HEAD:refs/heads/main
    if ($LASTEXITCODE -ne 0) { Stop-Here "git can't push to GitHub from here (is it signed in?). Nothing was changed." "push" }
    if (-not $Scratch) {
        $inno = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ }
        if (-not $inno) { Stop-Here "Inno Setup 6 isn't installed (winget install --id JRSoftware.InnoSetup -e --scope user)." "inno" }
    }
    if ($ghWarning) { $warnings += $ghWarning }
    # An older Banada Admin doesn't ask who it is for: say it here.
    $warnings += "Unless you choose everyone, only your PCs get this release."
    $choices = @()
    for ($i = 0; $i -lt $versions.Count; $i++) { $choices += @{ version = [string]$versions[$i]; label = [string]$labels[$i] } }
    $plan = @{
        protocol = 1; head = [string]$head; live_version = [string]$liveVersion; cargo_version = [string]$cargoVersion
        public_version = "$publicVersion"; private_version = "$pending"; private_notes = "$pendingNotes"; new_commits = [int]$commits.Count
        resume = [bool]$resume; versions = @($choices); picked = [int]$picked; notes = [string]$notes
        commits = @($commits | ForEach-Object { [string]$_ }); bot_plan = [string]$botPlan; warnings = @($warnings)
    }
    [System.IO.File]::WriteAllText((Join-Path $RunDir "plan.json"), (ConvertTo-Json $plan -Depth 5), $utf8)
    End-Run "done" "" ""
    exit 0
}

# --- The one question --------------------------------------------------------------------

function Ask {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    [System.Windows.Forms.Application]::EnableVisualStyles()
    $form = New-Object System.Windows.Forms.Form
    $form.Text = "Release Banada"
    $form.ClientSize = New-Object System.Drawing.Size 720, 660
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
    Add-Label "Who gets it" 54
    $who = New-Object System.Windows.Forms.ComboBox
    $who.DropDownStyle = "DropDownList"
    $who.Location = New-Object System.Drawing.Point 110, 50
    $who.Width = 400
    $choices = @()
    if ($commits.Count -or $resume) {
        $choices += @{ Id = "me"; Text = "Only my PCs (friends see nothing)" }
        $choices += @{ Id = "everyone"; Text = "Everyone" }
    }
    if ($pending) { $choices += @{ Id = "promote"; Text = "Give $pending, the build on my PCs, to everyone" } }
    $choices | ForEach-Object { [void]$who.Items.Add($_.Text) }
    $who.SelectedIndex = 0
    $form.Controls.Add($who)
    Add-Label "What friends will read (you can change it)" 90
    $notesBox = Add-Box $notes 114 190 $false
    Add-Label "What will ship" 316
    [void](Add-Box ($what -join "`r`n") 340 254 $true)
    $ownNotes = @{ text = $notes }
    $show = {
        $promoting = $choices[$who.SelectedIndex].Id -eq "promote"
        $pick.Enabled = -not $promoting
        # The signed notes can't be changed, and what was typed comes back.
        if ($promoting) { if (-not $notesBox.ReadOnly) { $ownNotes.text = $notesBox.Text }; $notesBox.Text = $pendingNotes }
        elseif ($notesBox.ReadOnly) { $notesBox.Text = $ownNotes.text }
        $notesBox.ReadOnly = $promoting
    }
    $who.Add_SelectedIndexChanged($show)
    & $show

    $no = New-Object System.Windows.Forms.Button
    $no.Text = "Cancel"; $no.DialogResult = "Cancel"
    $no.Location = New-Object System.Drawing.Point 474, 610
    $no.Size = New-Object System.Drawing.Size 100, 34
    $yes = New-Object System.Windows.Forms.Button
    $yes.Text = "Release"
    $yes.Add_Click({
        if ($choices[$who.SelectedIndex].Id -eq "promote" -or (Typed-Version $pick.Text)) { $form.DialogResult = "OK" }
        else { [void][System.Windows.Forms.MessageBox]::Show($form, "Type a version like 0.31.0, higher than $cargoVersion and not used before.", "Release Banada") }
    })
    $yes.Location = New-Object System.Drawing.Point 584, 610
    $yes.Size = New-Object System.Drawing.Size 120, 34
    $form.Controls.AddRange(@($no, $yes))
    $form.CancelButton = $no
    # Enter alone must never release: Cancel has the focus.
    $form.ActiveControl = $no
    $form.TopMost = $true

    if ($form.ShowDialog() -ne "OK") { return $null }
    $id = $choices[$who.SelectedIndex].Id
    $v = if ($id -eq "promote") { $pending } else { Typed-Version $pick.Text }
    @{ Version = $v; Notes = $notesBox.Text.Trim(); Audience = $id }
}

# What the owner confirmed in Banada Admin, checked against what is there now.
function Confirmed {
    $file = Join-Path $RunDir "request.json"
    if (-not (Test-Path $file)) { Stop-Here "nothing was confirmed. Nothing was changed." }
    $request = [System.IO.File]::ReadAllText($file, $utf8) | ConvertFrom-Json
    $age = (Now-Seconds) - [int64]$request.confirmed_at
    if ($request.protocol -ne 1 -or $age -gt 600 -or $age -lt -60) { Stop-Here "that confirmation is too old. Check again. Nothing was changed." "changed" }
    if ($request.head -ne $head -or $request.live_version -ne $liveVersion -or [bool]$request.resume -ne [bool]$resume) {
        Stop-Here "something new was added to main, or another release happened. Nothing was released." "changed"
    }
    # An Admin from before this asks nothing about who: then it is only the owner.
    $who = "$($request.audience)"
    if ($who -notin "me", "everyone", "promote") { $who = "me" }
    if ($who -eq "promote") {
        if (-not $pending -or "$($request.version)" -ne $pending) { Stop-Here "that private release isn't there any more. Nothing was changed." "changed" }
        return @{ Version = $pending; Notes = $pendingNotes; Audience = $who }
    }
    if (-not $commits.Count -and -not $resume) { Stop-Here "there is nothing new to build. Nothing was changed." "changed" }
    $typed = Typed-Version "$($request.version)"
    if (-not $typed -or $typed -ne "$($request.version)") { Stop-Here "$($request.version) can't be released from here. Nothing was changed." "version" }
    @{ Version = $typed; Notes = ("$($request.notes)" -replace "`r`n", "`n" -replace "`n", "`r`n").Trim(); Audience = $who }
}

if ($Admin -eq "run") { $answer = Confirmed }
elseif ($Unattended) {
    $answer = @{ Version = $versions[$picked]; Notes = $notes; Audience = $Audience }
    if ($Audience -eq "promote") { $answer = @{ Version = $pending; Notes = $pendingNotes; Audience = $Audience } }
} else { $answer = Ask }
if (-not $answer) { Write-Host "Cancelled. Nothing was changed."; exit 0 }
if (-not $answer.Notes) { Stop-Here "the notes are empty. Nothing was changed." }
$version = $answer.Version
$toAll = $answer.Audience -ne "me"
# A private release needs to know a PC of yours before anything is changed.
if (-not $toAll -and -not $Scratch) {
    $mine = $false
    $settings = Join-Path $env:LOCALAPPDATA "BanadaMods\settings.json"
    $owner = Join-Path (Split-Path -Parent ([System.IO.Path]::GetFullPath($Site))) "usage\owner.json"
    if (Test-Path $settings) { $mine = [bool](Get-Content $settings -Raw -Encoding UTF8 | ConvertFrom-Json).install_id }
    if (-not $mine -and (Test-Path $owner)) { $mine = @((Get-Content $owner -Raw -Encoding UTF8 | ConvertFrom-Json).pcs).Count -gt 0 }
    if (-not $mine) { Stop-Here "no PC is known to be yours. Open the installed Banada on this PC once, then try again. Nothing was changed." "owner" }
}

# The window may have been open for a while.
if (Other-Release) { Stop-Here "another release started meanwhile. Nothing was changed." }
Check-Clean
git fetch --quiet origin main
if ((git rev-parse HEAD) -ne $head -or (git rev-parse origin/main) -ne $head) {
    Stop-Here "main changed while the window was open. Start again to see what is new. Nothing was changed." "changed"
}
Write-Event "version" @{ version = [string]$version }

# Whether .github\workflows\tests.yml passed on exactly this commit of main. Anything else
# (still running, failed, GitHub not answering) means the tests run here.
function Tested-On-GitHub([string] $commit) {
    $runs = "actions/workflows/tests.yml/runs?head_sha=$commit&branch=main&per_page=20"
    try {
        # A trial run has no GitHub: it may be given a stand-in.
        if ($Scratch) {
            if (-not $env:BANADA_CHECKS_API) { return $false }
            $answer = Invoke-RestMethod -UseBasicParsing "$env:BANADA_CHECKS_API/$runs" -Headers @{ "User-Agent" = "release-script" } -TimeoutSec 20
        } elseif ("$(git remote get-url origin)" -match 'github\.com[:/]([^/]+/[^/]+?)(\.git)?/?$') {
            # Signed in, because a private repository tells nobody else.
            $repo = $Matches[1]
            $gh = (Get-Command gh -ErrorAction SilentlyContinue).Source
            if (-not $gh) { $gh = "$env:ProgramFiles\GitHub CLI\gh.exe" }
            $said = & $gh api "repos/$repo/$runs"
            if ($LASTEXITCODE -ne 0) { return $false }
            $answer = "$said" | ConvertFrom-Json
        } else { return $false }
        # Started by hand (or, once, by a push); the newest of those decides.
        $run = @($answer.workflow_runs | Where-Object { $_.event -in "push", "workflow_dispatch" })[0]
        return [bool]($run -and $run.head_sha -eq $commit -and $run.status -eq "completed" -and $run.conclusion -eq "success")
    } catch { return $false }
}

# --- 3 and 4. Version, checks, commit, tag, push -----------------------------------------

$temp = Join-Path $env:TEMP "banada-release-$version"
New-Item -ItemType Directory -Force $temp | Out-Null
$notesFile = Join-Path $temp "notes.txt"
[System.IO.File]::WriteAllText($notesFile, $answer.Notes, $utf8)

if ($answer.Audience -eq "promote") {
    Step "Giving $version to everyone" "publish"
    $tool = Join-Path $root "target\release\banada-admin.exe"
    if (-not (Test-Path $tool)) {
        cargo build --release -p banada-admin
        if ($LASTEXITCODE -ne 0) { Stop-Here "banada-admin didn't build. Nothing was changed." }
    }
    & $tool promote --site $Site --public-key-file (Join-Path $root "client\release_pubkey.txt")
    if ($LASTEXITCODE -ne 0) { Stop-Here "$version couldn't be given to everyone (see above). Everyone else still has $publicVersion." }
    Write-Mark "published" @{ version = [string]$version; audience = "promote" }
    $live_ok = Check-Live $version $temp
    Publish-GitHub $version
    Update-Bot
    if ($live_ok) { Tell-Discord $version $notesFile }
    if ($problems.Count) {
        $problems | ForEach-Object { Write-Host "  $_" -ForegroundColor Yellow }
        End-Run "problems" "" "Banada $version is out, but not everything worked."
        Finish 1
    }
    Write-Host "Banada $version is out to everyone." -ForegroundColor Green
    End-Run "done" "" "Banada $version is out to everyone."
    Finish 0
}

# Only ever puts back these files, which were clean before, and leaves one that somebody
# else has edited since this script wrote it.
$script:written = @{}
function Edited-Since {
    @($script:written.Keys | Where-Object { $_ -ne "Cargo.lock" -and (Get-FileHash (Join-Path $root $_) -Algorithm SHA256).Hash -ne $script:written[$_] })
}
function Undo-Version {
    $theirs = @(Edited-Since)
    git restore --staged --worktree -- @($files | Where-Object { $theirs -notcontains $_ })
    if ($theirs.Count) { Write-Host "Left as somebody else has it now: $($theirs -join ', ')" -ForegroundColor Yellow }
    else { Write-Mark "files_back" }
    $script:setting = $false
}

if (-not $resume) {
    Step "Setting the version to $version" "version"
    $headline = (($answer.Notes -split "\r?\n" | ForEach-Object { ($_ -replace '^\s*-\s*', '').Trim().TrimEnd('.') } | Where-Object { $_ }) -join "; ")
    # Literal replacements: the text may hold a "$".
    function Swap($file, $pattern, [scriptblock] $with) {
        $text = Read-Text $file
        $m = [regex]::Match($text, $pattern)
        if (-not $m.Success) { Undo-Version; Stop-Here "$file doesn't look as expected, so the version couldn't be set. Nothing was released." }
        Write-Text $file ($text.Substring(0, $m.Index) + (& $with $m) + $text.Substring($m.Index + $m.Length))
    }
    $script:setting = $true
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

    function Mark-Files {
        $hashes = @{}
        foreach ($file in $files) {
            $path = Join-Path $root $file
            if (Test-Path $path) { $hashes[$file] = (Get-FileHash $path -Algorithm SHA256).Hash }
        }
        $script:written = $hashes
        Write-Mark "files_set" @{ head = [string]$head; hashes = $hashes }
    }
    # Cargo.lock holds the version too, and goes into the same commit.
    cargo update --workspace --offline
    if ($LASTEXITCODE -ne 0) { Write-Host "Cargo.lock wasn't brought up to date; the build does it." -ForegroundColor Yellow }
    Mark-Files
    $script:setting = $false

    if ($fast) {
        Write-Host ""
        Write-Host "Development release: tests and clippy are left out."
    } elseif (Tested-On-GitHub $head) {
        Step "Tests already passed on GitHub for this commit, so they aren't run again" "tests"
        Step "Clippy passed there too" "clippy"
    } else {
        Step "Running every test (a few minutes)" "tests"
        cargo test --workspace -j 2
        if ($LASTEXITCODE -ne 0) { Undo-Version; Stop-Here "a test failed (see above). Nothing was released, and the files are back as they were." }
        Step "Running clippy" "clippy"
        cargo clippy --workspace --all-targets -j 2 -- -D warnings
        if ($LASTEXITCODE -ne 0) { Undo-Version; Stop-Here "clippy has a warning or an error (see above). Nothing was released, and the files are back as they were." }
    }

    # Another thread may have edited the checkout during the tests; that must not ship.
    $others = @(git status --porcelain | Where-Object { $files -notcontains $_.Substring(3) })
    $theirs = @(Edited-Since)
    if ($theirs.Count) { $others += $theirs }
    if ($others.Count -or (git rev-parse HEAD) -ne $head) {
        Write-Host ($others -join "`n")
        Undo-Version
        Stop-Here "someone changed the checkout during the tests. Nothing was released."
    }

    Step "Committing, tagging and pushing $version" "push"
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
    Write-Mark "pushed"
}

# --- 5. Build and publish ----------------------------------------------------------------

Step "Building and publishing $version"
Check-Clean
# release.ps1 reports its steps and problems into an events file, Admin's or one of our own.
$events = $script:EventsFile
if (-not $events) { $events = Join-Path $temp "events.jsonl"; Remove-Item $events -ErrorAction SilentlyContinue }
$release = @("-Site", $Site, "-Notes", $notesFile, "-Events", $events)
$release += if ($toAll) { "-Everyone" } else { "-OwnerOnly" }
if ($Scratch) {
    $release += @("-ServerUrl", $Live, "-NoInstall", "-ServerTask", "BanadaServerTest")
}
if ($fast) {
    $env:CARGO_PROFILE_RELEASE_LTO = "off"
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16"
    $env:CARGO_PROFILE_RELEASE_INCREMENTAL = "true"
    # One job for each thread, but no more than one for every 2 GB of memory.
    $jobs = [Environment]::ProcessorCount
    if (Get-Command Get-CimInstance -ErrorAction SilentlyContinue) {
        $memory = (Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue).TotalPhysicalMemory
        if ($memory) { $jobs = [Math]::Min($jobs, [int][Math]::Floor($memory / 2GB)) }
    }
    $env:BANADA_BUILD_JOBS = [Math]::Max(2, $jobs)
}
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "release.ps1") @release
if ($LASTEXITCODE -ne 0) {
    Stop-Here "$version is tagged on GitHub but NOT published (see above). Friends still get $publicVersion. Release it again to finish it."
}
if (Test-Path $events) {
    foreach ($line in [System.IO.File]::ReadAllLines($events)) {
        try { $event = ConvertFrom-Json $line } catch { continue }
        if ($event.event -eq "problem") { $problems += [string]$event.text }
    }
}

# --- 6. Live check and Banada Bot --------------------------------------------------------

if ($toAll) {
    $live_ok = Check-Live $version $temp
    Publish-GitHub $version
    Update-Bot
} else {
    $live_ok = Check-Private $version $publicVersion
}

# Last, so the bot is the new one. Friends are only told about a download that works, and a
# post that fails is no reason to call the release failed.
if ($toAll -and $live_ok) { Tell-Discord $version $notesFile }
$out = if ($toAll) { "Banada $version is out." } else { "Banada $version is on your PCs only. Everyone else still has $publicVersion." }

Write-Host ""
if ($problems.Count) {
    Write-Host "Banada $version is published, but:" -ForegroundColor Yellow
    $problems | ForEach-Object { Write-Host "  $_" -ForegroundColor Yellow }
    End-Run "problems" "" "Banada $version is out, but not everything worked."
    Finish 1
}
Write-Host $out -ForegroundColor Green
End-Run "done" "" $out
Finish 0
