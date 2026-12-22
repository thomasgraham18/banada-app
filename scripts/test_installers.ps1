# Updates Banada, Banada Admin and Banada Panel over an existing install and
# checks that no shortcut is rewritten or brought back. It installs and
# uninstalls for real, so it only runs on a throwaway machine (GitHub's).
# A small Windows program stands in for the apps: only the installers are tried.
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "this installs and uninstalls the real apps: CI only" }
$root = Split-Path -Parent $PSScriptRoot
$work = Join-Path $env:RUNNER_TEMP "installer-test"
New-Item -ItemType Directory -Force $work | Out-Null
$iscc = Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"
$exe = Join-Path $work "stand-in.exe"
Copy-Item "$env:SystemRoot\System32\whoami.exe" $exe
Set-Content (Join-Path $work "repo.txt") $root
$silent = "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"
$pins = Join-Path $env:APPDATA "Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
New-Item -ItemType Directory -Force $pins | Out-Null
$failures = @()

function Run($file, $arguments) {
    $p = Start-Process $file -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(120000) -or $p.ExitCode -ne 0) { throw "$file failed ($($p.ExitCode))" }
}
# The file id changes when a file is deleted and made again, even within a second.
function Look($path) {
    if (-not (Test-Path $path)) { return "missing" }
    $item = Get-Item $path
    "$(fsutil file queryfileid $path) $($item.CreationTimeUtc.Ticks) $($item.LastWriteTimeUtc.Ticks) $((Get-FileHash $path).Hash)"
}
function Check($ok, $what) {
    if ($ok) { Write-Host "  ok    $what" } else { Write-Host "  FAIL  $what"; $script:failures += $what }
}

foreach ($app in @(
        @{ Name = "Banada"; Iss = "banada.iss" },
        @{ Name = "Banada Admin"; Iss = "banada-admin.iss" },
        @{ Name = "Banada Panel"; Iss = "banada-panel.iss" })) {
    $name = $app.Name
    Write-Host "== $name"
    $setups = foreach ($version in "0.0.1", "0.0.2") {
        $out = Join-Path $work "$name-$version"
        & $iscc "/DAppVersion=$version" "/DSourceExe=$exe" "/DRepoFile=$work\repo.txt" "/O$out" /Q (Join-Path $root "installer\$($app.Iss)")
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed on $($app.Iss)" }
        (Get-Item "$out\*-setup.exe").FullName
    }
    $desktop = Join-Path ([Environment]::GetFolderPath("Desktop")) "$name.lnk"
    $start = Join-Path ([Environment]::GetFolderPath("Programs")) "$name.lnk"
    $pin = Join-Path $pins "$name.lnk"
    $uninstall = Join-Path $env:LOCALAPPDATA "Programs\$name\unins000.exe"
    $installed = { (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*" | Where-Object DisplayName -eq $name).DisplayVersion }

    Run $setups[0] ($silent + "/TASKS=desktopicon")
    Check ((Test-Path $desktop) -and (Test-Path $start)) "a first install makes both shortcuts"
    Copy-Item $start $pin
    $before = @{}
    foreach ($link in $desktop, $start, $pin) { $before[$link] = Look $link }
    Start-Sleep 3
    Run $setups[1] $silent
    Check ((& $installed) -eq "0.0.2") "the update took"
    foreach ($link in $desktop, $start, $pin) { Check ((Look $link) -eq $before[$link]) "the update left $link alone" }
    Run $uninstall $silent
    Start-Sleep 5 # the uninstaller finishes from a copy of itself
    Check (-not (Test-Path $desktop) -and -not (Test-Path $start)) "uninstalling after an update still removes both"
    Remove-Item $pin -ErrorAction SilentlyContinue

    Run $setups[0] ($silent + "/TASKS=desktopicon")
    Remove-Item $desktop, $start
    Run $setups[1] $silent
    Check ((& $installed) -eq "0.0.2") "the second update took"
    Check (-not (Test-Path $desktop)) "a deleted desktop shortcut stays deleted"
    Check (-not (Test-Path $start)) "a deleted Start menu shortcut stays deleted"
    Run $uninstall $silent
    Start-Sleep 5
}
if ($failures) { throw "$($failures.Count) checks failed" }
