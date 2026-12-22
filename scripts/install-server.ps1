<#
.SYNOPSIS
  Install, update or remove the standalone Banada server (banada-server.exe).

.DESCRIPTION
  The standalone server serves <workspace>\site on 127.0.0.1:8787 (what the
  Cloudflare Tunnel points at) with no window and without the admin GUI open.
  It starts when you log on to Windows, runs in the background, and writes
  %LOCALAPPDATA%\BanadaServer\server.log.

  Installing:
    - copies banada-server.exe to %LOCALAPPDATA%\BanadaServer\
    - registers a per-user scheduled task "BanadaServer" that starts at log-on
      and restarts the server if it ever stops (no administrator rights needed)
    - starts it now and checks that it answers

  Updating is the same command again: it stops the running server, puts the new
  exe in as a fresh file and starts it again, then checks the server's log says
  the new version started (it fails loudly if an older one is still serving). scripts\release.ps1 does that for you after a release
  when the task is already installed. -Site and -Port default to what the task
  already uses.

  Only one server can use a port. Close the admin GUI's own server first (its
  "stop" button) or let it notice the standalone one; see HOSTING.md.

.EXAMPLE
  .\scripts\install-server.ps1 -Site C:\Users\you\Documents\banada-workspace\site
.EXAMPLE
  .\scripts\install-server.ps1            # update to the freshly built exe
.EXAMPLE
  .\scripts\install-server.ps1 -Remove    # stop it and remove the task
.EXAMPLE
  # Try it without touching the real setup:
  .\scripts\install-server.ps1 -Site .\example-server -Port 8790 -TaskName BanadaServerTest -InstallDir $env:TEMP\banada-server-test
#>
param(
    [string] $Site = "",
    [int] $Port = 0,
    [string] $Exe = "",
    [string] $TaskName = "BanadaServer",
    [string] $InstallDir = "",
    [switch] $Remove
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$realDir = Join-Path $env:LOCALAPPDATA "BanadaServer"
# Another task (a test server) keeps to its own folder, never the real server's.
if (-not $InstallDir -and $TaskName -ne "BanadaServer") {
    $own = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    $InstallDir = if ($own) { Split-Path -Parent ($own.Actions | Select-Object -First 1).Execute }
        else { Join-Path $env:LOCALAPPDATA $TaskName }
}
if (-not $InstallDir) { $InstallDir = $realDir }
if ($TaskName -ne "BanadaServer" -and $InstallDir.TrimEnd('\') -ieq $realDir) {
    Write-Host "server install failed: the task $TaskName may not use the real server's folder ($realDir)." -ForegroundColor Red
    exit 1
}
$target = Join-Path $InstallDir "banada-server.exe"
. (Join-Path $PSScriptRoot "release-steps.ps1")
# Set once the old server is stopped: from then on a failure puts it back.
$script:stopped = $false
# Set once the old exe is moved aside: only then is there something to put back.
$script:moved = $false

function Fail($message) {
    Write-Host "server install failed: $message" -ForegroundColor Red
    if ($script:stopped) { Restore-Old }
    exit 1
}

# The site must not stay down because an update failed: put the old exe back and start it.
function Restore-Old {
    $script:stopped = $false
    if ($script:moved -and (Test-Path "$target.old")) {
        Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
        # It may be ending already, which makes Kill throw.
        Get-Process -Name "banada-server" -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -and $_.Path -ieq $target } |
            ForEach-Object { try { $_.Kill(); $_.WaitForExit(5000) | Out-Null } catch { } }
        foreach ($try in 1..10) {
            try { Move-Item "$target.old" $target -Force; break }
            catch { if ($try -eq 10) { Write-Host "  the old server couldn't be moved back: $_" -ForegroundColor Red } else { Start-Sleep -Milliseconds 500 } }
        }
    }
    if (Start-AndWait) { Write-Host "  the server that was running before is started again and answers." -ForegroundColor Yellow }
    else { Write-Host "  and the server that was running before doesn't answer on port $Port. Run this again." -ForegroundColor Red }
}

# Start the task and wait for an answer (the server needs a moment to bind). A start right
# after the exe was swapped can fail with "file not found" while Windows (antivirus) is
# still checking the new file, and the task's own restarts only cover a server that stops,
# not one that never started: so start it again, up to 5 times, until it answers.
function Start-AndWait {
    foreach ($try in 1..5) {
        if ($try -gt 1) {
            Write-Host "  the server didn't start yet; starting it again ($try of 5)"
            Start-Sleep -Seconds 2
        }
        try { Start-ScheduledTask -TaskName $TaskName } catch { Write-Host "  $_"; continue }
        foreach ($i in 1..10) {
            Start-Sleep -Milliseconds 500
            try {
                $r = Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$Port/catalog.json" -TimeoutSec 3
                if ($r.StatusCode -eq 200) { return $true }
            } catch {
                # 403: it answers, with access control on (this request has no install id).
                if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 403) { return $true }
            }
        }
    }
    return $false
}

# Stop only banada-server processes: the copy in the install folder (paths are
# compared without case, as Windows does) and any banada-server still holding
# the port, wherever it runs from. Never another program.
function Stop-Server([int] $OnPort) {
    Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    $holders = @()
    if ($OnPort) {
        $holders = @(Get-NetTCPConnection -LocalPort $OnPort -State Listen -ErrorAction SilentlyContinue |
            ForEach-Object { $_.OwningProcess })
    }
    Get-Process -Name "banada-server" -ErrorAction SilentlyContinue |
        Where-Object { ($_.Path -and $_.Path -ieq $target) -or ($holders -contains $_.Id) } |
        ForEach-Object {
            Write-Host "  stopping banada-server (pid $($_.Id), $($_.Path))"
            $_.Kill(); $_.WaitForExit(5000) | Out-Null
        }
    if (Get-Process -Name "banada-server" -ErrorAction SilentlyContinue | Where-Object { $_.Path -ieq $target }) {
        Fail "the old server in $InstallDir won't stop. Stop it in Task Manager and run this again."
    }
}

# Put the new exe in as a fresh file instead of writing over the old one: it is copied
# beside before the server is stopped, then the old one is moved aside (and kept until the
# new one has answered) and the new one moved in. (Updating it in place once kept an old
# version starting, release after release.)
function Replace-Exe {
    $outgoing = "$target.old"
    if (Test-Path $outgoing) { Remove-Item $outgoing -Force -ErrorAction SilentlyContinue }
    if (Test-Path $target) {
        Move-Item $target $outgoing -Force
        $script:moved = $true
    }
    Move-Item "$target.new" $target -Force
}

# The version an exe says it is ("banada-server 0.8.0" -> "0.8.0").
function Exe-Version($path) {
    $line = (& $path --version 2>$null | Select-Object -First 1)
    if ($line -match '(\d+\.\d+\.\d+\S*)') { return $Matches[1] }
    return ""
}

$task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue

if ($Remove) {
    Stop-Server 0
    if ($task) { Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false }
    Write-Host "Removed the task and stopped the server. Files left in $InstallDir (delete if you like)."
    exit 0
}

# Defaults from the existing task, so an update needs no arguments.
if ($task) {
    $old = ($task.Actions | Select-Object -First 1).Arguments
    if (-not $Site -and $old -match '--site "([^"]+)"') { $Site = $Matches[1] }
    if (-not $Port -and $old -match '--port (\d+)') { $Port = [int]$Matches[1] }
}
if (-not $Port) { $Port = 8787 }
if (-not $Site) { Fail "give -Site <workspace>\site (the folder that holds catalog.json)" }
$Site = (Resolve-Path $Site).Path
if (-not (Test-Path (Join-Path $Site "catalog.json"))) {
    Fail "no catalog.json in $Site. Publish once with the admin tool first."
}
if (-not $Exe) { $Exe = Join-Path $root "target\release\banada-server.exe" }
if (-not (Test-Path $Exe)) { Fail "no $Exe. Build it: cargo build --release -p banada-admin" }

$want = Exe-Version $Exe
if (-not $want) { Fail "$Exe didn't say its version (banada-server --version)" }
$log = Join-Path $InstallDir "server.log"
$logLinesBefore = if (Test-Path $log) { @(Get-Content $log).Count } else { 0 }

New-Item -ItemType Directory -Force $InstallDir | Out-Null
Copy-Item $Exe "$target.new" -Force
$redirected = Redirected-To "$target.new"
if ($redirected) {
    Fail "this was started from inside another app, so the new server landed in $redirected. The running one was left alone. Run this from a normal terminal."
}
# Any error from here on also puts the old server back.
trap {
    Write-Host "server install failed: $_" -ForegroundColor Red
    if ($script:stopped) { Restore-Old }
    exit 1
}
$script:stopped = [bool]$task
Stop-Server $Port
Replace-Exe

$action = New-ScheduledTaskAction -Execute $target -WorkingDirectory $InstallDir `
    -Argument "--site `"$Site`" --port $Port"
$trigger = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
# Keep running on battery, no time limit, and start again (up to 5 times, a minute
# apart) if it stops, for example because the port was busy during start-up.
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 5 -RestartInterval (New-TimeSpan -Minutes 1) `
    -MultipleInstances IgnoreNew
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
    -Principal $principal -Description "Serves the Banada site folder (banada-server.exe)" -Force | Out-Null
if (-not (Start-AndWait)) {
    Fail "the server didn't answer on port $Port. Is another program (the admin GUI's server?) using it? See $log"
}

# Answering isn't enough: an older server could still be the one answering.
# The new one writes "banada-server <version> serving ..." when it starts.
$started = $null
foreach ($i in 1..10) {
    $all = if (Test-Path $log) { @(Get-Content $log) } else { @() }
    # A log that got shorter was rotated (server.log.1): read it from the top.
    $skip = if ($all.Count -lt $logLinesBefore) { 0 } else { $logLinesBefore }
    $new = @($all | Select-Object -Skip $skip)
    $started = $new | Where-Object { $_ -match 'banada-server \S+ serving' -or $_ -match "couldn't start" } | Select-Object -Last 1
    if ($started) { break }
    Start-Sleep -Milliseconds 500
}
if (-not $started) {
    Fail "the server answers, but its log shows no new start. Another server may be holding port $Port. See $log"
}
if ($started -notmatch "banada-server $([regex]::Escape($want)) serving") {
    Fail "expected banada-server $want to start, but the log says: $started"
}
$script:stopped = $false
Remove-Item "$target.old" -Force -ErrorAction SilentlyContinue
Write-Host "Banada server $want is running: http://127.0.0.1:$Port serving $Site" -ForegroundColor Green
Write-Host "  starts at every log-on; log: $InstallDir\server.log"
# Told apart from an earlier command's exit code by whoever called this with "&".
exit 0
