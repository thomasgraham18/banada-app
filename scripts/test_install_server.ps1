# Tries install-server.ps1's rollback for real: a scheduled task, a port, a bad update.
# Only on GitHub's throwaway machines (.github/workflows/release-script.yml), after
# `cargo build -p banada-admin`. ASCII only (Windows PowerShell 5.1).
if ($env:GITHUB_ACTIONS -ne "true") { Write-Host "test_install_server.ps1 only runs on GitHub's machines."; exit 1 }
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$install = Join-Path $env:RUNNER_TEMP "server-test"
$site = Join-Path $root "example-server"
$port = 8790
$script = Join-Path $PSScriptRoot "install-server.ps1"

function Run-Install($exe) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script -Site $site -Port $port -TaskName BanadaServerTest -InstallDir $install -Exe $exe | Out-Host
    return $LASTEXITCODE
}
function Answers {
    try { return (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$port/catalog.json" -TimeoutSec 5).StatusCode -eq 200 }
    catch { return $false }
}
function Expect($what, [bool] $ok) {
    if (-not $ok) { Write-Host "FAILED: $what" -ForegroundColor Red; exit 1 }
    Write-Host "ok: $what" -ForegroundColor Green
}
# A tiny program that says it is a version and then does nothing.
function Make-Exe($name, $says) {
    $out = Join-Path $env:RUNNER_TEMP "$name.exe"
    Add-Type -OutputType ConsoleApplication -OutputAssembly $out -TypeDefinition "public class P$name { public static void Main(string[] a) { if (a.Length == 1 && a[0] == `"--version`") System.Console.WriteLine(`"$says`"); } }"
    return $out
}

$good = Join-Path $root "target\debug\banada-server.exe"
Expect "the first install works" ((Run-Install $good) -eq 0)
Expect "and answers" (Answers)
$installed = Join-Path $install "banada-server.exe"
$hash = (Get-FileHash $installed).Hash
Expect "an update to the same exe works" ((Run-Install $good) -eq 0)

Expect "a server that never serves is reported" ((Run-Install (Make-Exe "broken" "banada-server 9.9.9")) -ne 0)
Expect "the one before is put back" ((Get-FileHash $installed).Hash -eq $hash)
Expect "and answers again" (Answers)

Expect "an exe without a version is refused" ((Run-Install (Make-Exe "mute" "hello")) -ne 0)
Expect "without stopping the server" (Answers)

Stop-ScheduledTask -TaskName BanadaServerTest
Unregister-ScheduledTask -TaskName BanadaServerTest -Confirm:$false
exit 0
